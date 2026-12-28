#!/usr/bin/env node
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
let failures = 0;
function expect(name, condition, detail = "") {
	if (condition) console.log(`PASS ${name}`);
	else {
		failures += 1;
		console.error(`FAIL ${name}${detail ? `\n  ${detail}` : ""}`);
	}
}

// The ko(...) call that holds `needle`, split into its literal arguments.
function koCall(source, needle) {
	const at = source.indexOf(needle);
	if (at < 0) return null;
	const start = source.lastIndexOf("ko(", at);
	const literal = /\s*(?:"((?:[^"\\]|\\.)*)"|`((?:[^`\\]|\\.)*)`)\s*([,)])/y;
	const args = [];
	literal.lastIndex = start + 3;
	for (let match; (match = literal.exec(source));) {
		args.push(match[1] ?? match[2]);
		if (match[3] === ")") break;
	}
	return { start, args };
}

const defaults = read("src/stage-startup-defaults.js");
{
	const presets = defaults.slice(defaults.indexOf("export const SHOT_ASPECT_PRESETS"), defaults.indexOf("});", defaults.indexOf("export const SHOT_ASPECT_PRESETS")));
	const titles = [...presets.matchAll(/title: ([^}]+?) \}\)/g)].map((match) => match[1]);
	expect("only the 12:7 widescreen preset overrides the dimensions tooltip",
		titles.length === 1 && titles[0].includes("12:7"), JSON.stringify(titles));
	for (const title of titles) {
		expect(`the aspect tooltip is translated: ${title}`, /^ko\("[^"]+", "[^"]*[가-힯][^"]*", "[^"]*[㐀-鿿][^"]*"\)$/.test(title));
		expect(`the aspect tooltip names no tool or provider: ${title}`, !/inbetweener|\bFal\b|\bH3\b/i.test(title));
	}
}
{
	const call = koCall(read("src/scene-node/source-session.js"), "Saved scenes were unreadable");
	expect("the unreadable-scenes toast is a three-locale ko() call", call?.args.length === 3, JSON.stringify(call?.args));
	for (const [index, text] of (call?.args ?? []).entries()) {
		expect(`the unreadable-scenes toast shows no storage key (argument ${index + 1})`, !/SCENES_QUARANTINE_KEY|cozyclay\./.test(text), text);
	}
}
if (failures) {
	console.error(`${failures} app copy check(s) failed`);
	process.exit(1);
}
console.log("all app copy checks PASS");
