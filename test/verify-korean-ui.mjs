#!/usr/bin/env node
// The editor defaults to English, also in a Korean browser. A stored language takes precedence.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";


function source(path) {
	return readFileSync(path, "utf8");
}

function includesAll(path, values) {
	const text = source(path);
	for (const value of values) assert.ok(text.includes(value), `${path} is missing the Korean UI copy "${value}"`);
}

// Every ko() pair must carry a non-empty English default and a non-empty
// Korean option.
function assertKoPairsHaveBothSides(path) {
	const text = source(path);
	const pairs = [...text.matchAll(/ko\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)/g)];
	assert.ok(pairs.length > 0, `${path} has no ko("en", "ko") pairs to verify`);
	for (const [, en, koText] of pairs) {
		assert.ok(en.trim(), `${path} has an empty English default in ko(): ${koText}`);
		assert.ok(koText.trim(), `${path} has an empty Korean option in ko(): ${en}`);
	}
}

// Korean may only appear inside ko(...) calls, isKo branches, or the
// *_KO mapping tables — never as bare Korean in JSX or strings.
function assertKoreanInsideLocaleConstructs(path) {
	const lines = source(path).split("\n");
	let inKoTable = false;
	for (let index = 0; index < lines.length; index += 1) {
		const line = lines[index];
		if (/const\s+[A-Za-z0-9_]*_KO\s*=\s*\{/.test(line)) inKoTable = true;
		if (inKoTable && /^\s*};?\s*$/.test(line)) inKoTable = false;
		if (!/[\uAC00-\uD7AF]/.test(line.replace(/\/\/.*$/, ""))) continue;
		assert.ok(
			inKoTable || /ko\(/.test(line) || /\bisKo\b/.test(line),
			`${path}:${index + 1} — Korean UI copy outside ko()/isKo/KO table: ${line.trim()}`
		);
	}
}

// locale.js reads localStorage at module scope, so a fresh dynamic import with
// polyfilled browser globals exercises the default and saved-choice contracts.
async function loadLocaleModule(storedValue, browserLanguage = "ko-KR", storageThrows = false) {
	const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
	const previousNavigator = Object.getOwnPropertyDescriptor(globalThis, "navigator");
	Object.defineProperty(globalThis, "localStorage", {
		configurable: true,
		value: {
			getItem: (key) => {
				if (storageThrows) throw new Error("storage unavailable");
				return key === "cozyclay.locale" ? storedValue : null;
			},
			setItem() {},
			removeItem() {},
		},
	});
	Object.defineProperty(globalThis, "window", { configurable: true, value: {} });
	Object.defineProperty(globalThis, "navigator", { configurable: true, value: { language: browserLanguage } });
	try {
		const url = pathToFileURL(resolve("src/locale.js"));
		url.search = `verify=${storedValue}-${browserLanguage}-${storageThrows}-${Math.random().toString(36).slice(2)}`;
		return await import(url.href);
	} finally {
		if (previous) Object.defineProperty(globalThis, "localStorage", previous);
		else delete globalThis.localStorage;
		if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
		else delete globalThis.window;
		if (previousNavigator) Object.defineProperty(globalThis, "navigator", previousNavigator);
		else delete globalThis.navigator;
	}
}

const noChoice = await loadLocaleModule(null, "ko-KR");
assert.equal(noChoice.LOCALE, "en", "a Korean browser starts in English without a saved choice");
assert.equal(noChoice.isKo, false);
assert.equal((await loadLocaleModule("ko-KR", "ko-KR")).LOCALE, "en", "an invalid stored value falls back to English");
assert.equal((await loadLocaleModule(null, "ko-KR", true)).LOCALE, "en", "unavailable storage falls back to English");
const enLocale = await loadLocaleModule("en");
assert.equal(enLocale.LOCALE, "en");
assert.equal(enLocale.isKo, false);
assert.equal(enLocale.ko("Frame", "프레임"), "Frame");
assert.equal(enLocale.ko("Collapse timeline", "타임라인 접기"), "Collapse timeline");

const koLocale = await loadLocaleModule("ko");
assert.equal(koLocale.LOCALE, "ko");
assert.equal(koLocale.isKo, true);
assert.equal(koLocale.ko("Frame", "프레임"), "프레임");
assert.equal(koLocale.ko("Collapse timeline", "타임라인 접기"), "타임라인 접기");

for (const path of ["src/hierarchy-panel.jsx", "src/object-catalog.jsx", "src/error-boundary.jsx"]) {
	assertKoreanInsideLocaleConstructs(path);
	assertKoPairsHaveBothSides(path);
}
includesAll("src/shell/preference-controls.jsx", ["한국어로 전환", "한국어", "Switch to English"]);
includesAll("src/hierarchy-panel.jsx", ["이름 바꾸기", "장면 구조", "장면 계층", "프레임 맞추기", "장면 선택", "+ 새 장면", "장면은 최소 하나 필요합니다"]);
includesAll("src/motion/timeline.jsx", ["애니메이션 타임라인", "타임라인 펼치기"]);
includesAll("src/panels/PosePanel.jsx", ["포즈를 적용했어요", "인물 이미지"]);
// The public site keeps English document and manifest metadata.
const manifest = JSON.parse(source("public/manifest.webmanifest"));
assert.equal(manifest.lang, "en");
assert.match(source("index.html"), /<html lang="en">/);
console.log("all Korean option locale checks PASS");
