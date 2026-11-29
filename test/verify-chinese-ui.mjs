#!/usr/bin/env node
// Proves the Simplified Chinese option locale:
// - ko() keeps English as the default and uses Chinese only when the saved
//   choice in localStorage is "zh" (same rule as Korean), checked against a
//   stubbed localStorage;
// - every literal English default passed to ko() in src/ has an entry in the
//   central ZH dictionary, so no menu silently falls back to English;
// - Chinese copy never appears as an English default or as a bare string
//   outside ko() and the zh tables.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { readStudioSource } from "./bus/verify-domain-modules.mjs";
const HAN = /[\u3400-\u9fff]/;

function source(path) {
	if (path === "src/App.jsx") return readStudioSource();
	return readFileSync(resolve(path), "utf8");
}

function listCode(dir) {
	const out = [];
	for (const entry of readdirSync(dir, { withFileTypes: true })) {
		const path = join(dir, entry.name);
		if (entry.isDirectory()) out.push(...listCode(path));
		else if (/\.jsx?$/.test(entry.name)) out.push(path);
	}
	return out;
}

const files = listCode("src").map((path) => path.split("\\").join("/"));
const isLocaleZh = (path) => path.startsWith("src/locale-zh");

function decodeLiteral(raw, quote) {
	if (quote === '"') {
		try {
			return JSON.parse(`"${raw}"`);
		} catch {
			return raw;
		}
	}
	return raw.replace(/\\(['\\])/g, "$1");
}

const PAIR = /\bko\(\s*(?:"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)')\s*,\s*(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')(\s*,)?/g;
const pairs = [];
for (const file of files) {
	if (isLocaleZh(file)) continue;
	const text = source(file);
	for (const match of text.matchAll(PAIR)) {
		if (match[3]) continue;
		const line = text.slice(0, match.index).split("\n").length;
		const en = match[1] !== undefined ? decodeLiteral(match[1], '"') : decodeLiteral(match[2], "'");
		pairs.push({ file, line, en });
	}
}

const { ZH } = await import(pathToFileURL(resolve("src/locale-zh.js")).href);

assert.ok(pairs.length > 900, `expected more than 900 literal ko() pairs, found ${pairs.length}`);

const missing = pairs.filter((pair) => !(pair.en in ZH));
assert.equal(
	missing.length,
	0,
	`ZH is missing ${missing.length} English defaults:\n${missing
		.slice(0, 12)
		.map((pair) => `${pair.file}:${pair.line} ${JSON.stringify(pair.en)}`)
		.join("\n")}`,
);

for (const [key, value] of Object.entries(ZH)) {
	assert.ok(String(value).trim().length > 0, `ZH entry is empty: ${JSON.stringify(key)}`);
	assert.ok(!HAN.test(key), `Chinese leaked into an English key: ${JSON.stringify(key)}`);
}

for (const pair of pairs) {
	assert.ok(!HAN.test(pair.en), `Chinese in an English default at ${pair.file}:${pair.line}: ${pair.en}`);
}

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
const LOCALE_TOKEN = /(?:^|\W)zh:|\bZH_\w*|\bisZh\b|\w+_ZH\b|\bzh\b/;
for (const file of files) {
	if (isLocaleZh(file) || TABLE_FILES.has(file)) continue;
	const lines = source(file).split("\n");
	lines.forEach((line, index) => {
		const code = line.replace(/\/\/.*$/, "");
		if (!HAN.test(code)) return;
		if (line.includes("ko(")) return;
		const window = lines.slice(Math.max(0, index - 2), index + 3).join("\n");
		if (window.includes("ko(")) return;
		if (LOCALE_TOKEN.test(line)) return;
		assert.fail(`${file}:${index + 1} has Chinese UI copy outside ko() / zh tables: ${line.trim()}`);
	});
}

let loadCount = 0;
async function loadLocale(storedValue, storageThrows = false) {
	const names = ["localStorage", "window", "navigator"];
	const saved = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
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
	try {
		for (const name of names) {
			Object.defineProperty(globalThis, name, { value: stubs[name], configurable: true, writable: true });
		}
		loadCount += 1;
		return await import(`${pathToFileURL(resolve("src/locale.js")).href}?case=${loadCount}`);
	} finally {
		names.forEach((name, index) => {
			if (saved[index]) Object.defineProperty(globalThis, name, saved[index]);
			else delete globalThis[name];
		});
	}
}

{
	const locale = await loadLocale(null);
	assert.equal(locale.LOCALE, "en", "a Chinese browser still starts in English without a saved choice");
	assert.equal(locale.isZh, false);
}
{
	const locale = await loadLocale("zh-CN");
	assert.equal(locale.LOCALE, "en", "an invalid stored value falls back to English");
}
{
	const locale = await loadLocale(null, true);
	assert.equal(locale.LOCALE, "en", "unavailable storage falls back to English");
}
{
	const locale = await loadLocale("zh");
	assert.equal(locale.LOCALE, "zh");
	assert.equal(locale.isKo, false);
	assert.equal(locale.isZh, true);
	assert.equal(locale.ko("Frame", "프레임", "画面"), "画面", "an explicit third argument wins");
	assert.equal(locale.ko("Settings", "설정"), ZH["Settings"], "zh uses the dictionary");
	assert.notEqual(locale.ko("Settings", "설정"), "Settings", "zh does not show English for Settings");
	assert.equal(
		locale.ko("This string has no translation", "번역 없음"),
		"This string has no translation",
		"unknown copy falls back to English",
	);
}
{
	const locale = await loadLocale("ko");
	assert.equal(locale.ko("Settings", "설정", "设置"), "설정", "Korean still wins when chosen");
}
{
	const locale = await loadLocale("en");
	assert.equal(locale.ko("Settings", "설정", "设置"), "Settings");
}

const localeSource = source("src/locale.js");
assert.match(localeSource, /LOCALES = new Set\(\["en", "ko", "zh"\]\)/, "locale.js accepts zh");
assert.match(localeSource, /export const isZh = LOCALE === "zh"/, "locale.js exposes isZh");
assert.match(localeSource, /zhText \?\? ZH\[en\] \?\? en/, "zh falls back from the third argument to the dictionary to English");

// Wiring: language pickers, first-run cue and document language.
assert.match(source("src/shell/preference-controls.jsx"), /切换到中文/, "Preferences names the switch in Chinese");
assert.match(source("src/shell/preference-controls.jsx"), /简体中文/, "Preferences offers 简体中文");
assert.match(source("src/main.jsx"), /LOCALE === "zh" \? "zh-CN" : LOCALE/, "the document language is zh-CN in Chinese");
assert.equal(JSON.parse(source("public/manifest.webmanifest")).lang, "en", "the manifest stays English by default");
assert.match(source("index.html"), /<html lang="en">/, "index.html stays English by default");
assert.match(source("src/shot.js"), /Camera move:/, "model-facing prompt text stays English");
assert.match(source("src/shot.js"), /Use the attached blocking frame ONLY/, "model-facing prompt text stays English");

console.log(`verify-chinese-ui: all Chinese option locale checks pass (${pairs.length} ko() pairs, ${Object.keys(ZH).length} ZH entries)`);
