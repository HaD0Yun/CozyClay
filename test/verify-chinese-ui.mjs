#!/usr/bin/env node
// Simplified Chinese option locale verification.
//
// Chinese follows the Korean rule: English by default, Chinese only when the
// saved choice is "zh". The call sites stay ko("en", "ko"); Chinese comes from
// a central dictionary keyed by the English default. So this test proves:
//   1. every literal English default in src/ has a dictionary entry;
//   2. Chinese never leaks into an English default or bare copy;
//   3. ko() picks the right text for each saved choice.
// Paths are relative to the repository root, where the runner starts tests.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { ZH } from "../src/locale-zh.js";
import { readStudioSource } from "./bus/verify-domain-modules.mjs";

const HAN = /[\u3400-\u9FFF]/;

function source(path) {
	return path === "src/App.jsx" ? readStudioSource() : readFileSync(path, "utf8");
}

function sourceFiles(directory) {
	return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
		const path = join(directory, entry.name).split("\\").join("/");
		if (entry.isDirectory()) return sourceFiles(path);
		return /\.(js|jsx)$/.test(entry.name) ? [path] : [];
	});
}

// The zh tables are the dictionary itself; they are what the scans check against.
const scanned = sourceFiles("src").filter((path) => !path.startsWith("src/locale-zh"));

// A ko() pair: two plain string literals and nothing after them. A third
// argument carries its own Chinese, and template literals cannot be looked up.
const LITERAL = String.raw`"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'`;
const PAIR = new RegExp(String.raw`(?<![\w$])ko\(\s*(${LITERAL})\s*,\s*(${LITERAL})\s*,?\s*\)`, "g");

function decodeLiteral(literal) {
	if (literal.startsWith('"')) return JSON.parse(literal);
	return literal.slice(1, -1).replace(/\\(['"\\])/g, "$1");
}

const lineAt = (text, index) => text.slice(0, index).split("\n").length;

const pairs = scanned.flatMap((path) => {
	const text = source(path);
	return [...text.matchAll(PAIR)].map((match) => ({ path, line: lineAt(text, match.index), en: decodeLiteral(match[1]) }));
});

// Dictionary coverage.
assert.ok(pairs.length > 900, `expected more than 900 literal ko() pairs, found ${pairs.length}`);
const missing = pairs.filter((pair) => !Object.hasOwn(ZH, pair.en));
assert.equal(
	missing.length,
	0,
	`${missing.length} ko() English defaults have no ZH entry, e.g. ${missing.slice(0, 12).map((pair) => `${pair.path}:${pair.line} ${JSON.stringify(pair.en)}`).join("; ")}`,
);
for (const [key, value] of Object.entries(ZH)) {
	assert.ok(typeof value === "string" && value.trim(), `ZH entry ${JSON.stringify(key)} has an empty translation`);
	assert.ok(!HAN.test(key), `ZH key ${JSON.stringify(key)} contains Chinese; keys are the English defaults`);
}
for (const pair of pairs) {
	assert.ok(!HAN.test(pair.en), `${pair.path}:${pair.line} has Chinese in a ko() English default: ${JSON.stringify(pair.en)}`);
}

// Bare Chinese copy: only inside ko(), near a ko() call, or behind a locale token.
const TABLE_FILES = new Set([
	"src/use-case-question.jsx",
	"src/shot-guides.js",
	"src/first-success-guide.jsx",
	"src/stage-hdr.js",
	"src/range-pin-panel.jsx",
	"src/character-kind.js",
	"src/settings-menu.jsx",
	"src/shell/preference-controls.jsx",
]);
const LOCALE_TOKEN = /\bzh:|\bZH_\w*|\bisZh\b|\w_ZH\b|\bzh\b/;

for (const path of scanned.filter((file) => !TABLE_FILES.has(file))) {
	const lines = source(path).split("\n");
	lines.forEach((line, index) => {
		if (!HAN.test(line.replace(/\/\/.*$/, ""))) return;
		const nearby = lines.slice(Math.max(0, index - 2), index + 3).join("\n");
		assert.ok(
			nearby.includes("ko(") || LOCALE_TOKEN.test(line),
			`${path}:${index + 1} has Chinese outside ko() and the zh tables: ${line.trim()}`,
		);
	});
}

// locale.js reads storage at module scope, so each case loads a fresh copy
// with stubbed browser globals and puts the real ones back afterwards.
async function loadLocale(storedValue, { storageThrows = false } = {}) {
	const names = ["localStorage", "window", "navigator"];
	const previous = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
	const stubs = {
		localStorage: {
			getItem(key) {
				if (storageThrows) throw new Error("storage unavailable");
				return key === "cozyclay.locale" ? storedValue : null;
			},
			setItem() {},
			removeItem() {},
		},
		window: { location: { reload() {} } },
		navigator: { language: "zh-CN" },
	};
	for (const name of names) Object.defineProperty(globalThis, name, { configurable: true, value: stubs[name] });
	try {
		const url = pathToFileURL(resolve("src/locale.js"));
		url.search = `verify-zh=${storedValue}-${storageThrows}-${Math.random().toString(36).slice(2)}`;
		return await import(url.href);
	} finally {
		names.forEach((name, index) => {
			if (previous[index]) Object.defineProperty(globalThis, name, previous[index]);
			else delete globalThis[name];
		});
	}
}

const unset = await loadLocale(null);
assert.equal(unset.LOCALE, "en", "a Chinese browser still starts in English without a saved choice");
assert.equal(unset.isZh, false, "no saved choice is not Chinese");
assert.equal((await loadLocale("zh-CN")).LOCALE, "en", "an invalid stored value falls back to English");
assert.equal((await loadLocale(null, { storageThrows: true })).LOCALE, "en", "unavailable storage falls back to English");

const zh = await loadLocale("zh");
assert.equal(zh.LOCALE, "zh", "a saved zh choice selects Chinese");
assert.equal(zh.isKo, false, "Chinese is not Korean");
assert.equal(zh.isZh, true, "isZh follows the saved choice");
assert.equal(zh.ko("Frame", "프레임", "画面"), "画面", "an explicit third argument wins over the dictionary");
const settings = zh.ko("Settings", "설정");
assert.equal(settings, ZH.Settings, "a pair reads the dictionary in Chinese");
assert.notEqual(settings, "Settings", "the dictionary translates Settings");
assert.equal(zh.ko("This string has no translation", "번역 없음"), "This string has no translation", "a missing entry falls back to English");
assert.equal((await loadLocale("ko")).ko("Settings", "설정", "设置"), "설정", "Korean ignores the Chinese argument");
assert.equal((await loadLocale("en")).ko("Settings", "설정", "设置"), "Settings", "English ignores both options");

// Source wiring, matched as text.
const localeSource = source("src/locale.js");
assert.match(localeSource, /LOCALES = new Set\(\["en", "ko", "zh"\]\)/, "locale.js accepts en, ko and zh");
assert.match(localeSource, /export const isZh = LOCALE === "zh"/, "locale.js exports isZh");
assert.match(localeSource, /zhText \?\? ZH\[en\] \?\? en/, "ko() falls back from the override to the dictionary to English");
const controls = source("src/shell/preference-controls.jsx");
assert.ok(controls.includes("切换到中文") && controls.includes("简体中文"), "the language control offers Simplified Chinese");
assert.ok(source("src/main.jsx").includes('LOCALE === "zh" ? "zh-CN" : LOCALE'), "main.jsx sets the document language to zh-CN in Chinese");
assert.equal(JSON.parse(source("public/manifest.webmanifest")).lang, "en", "the manifest stays English");
assert.match(source("index.html"), /<html lang="en">/, "index.html stays English");
// The model-facing prompt contract stays English on purpose.
assert.match(source("native/kernel/crates/cc-view/src/camera/shot.rs"), /Camera move:/, "prompt text stays English");
assert.match(source("native/kernel/crates/cc-view/src/camera/shot.rs"), /Use the attached blocking frame ONLY/, "prompt text stays English");

console.log(`verify-chinese-ui: all Chinese option locale checks pass (${pairs.length} pairs, ${Object.keys(ZH).length} ZH entries)`);
