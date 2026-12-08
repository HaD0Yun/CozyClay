#!/usr/bin/env node
// The camera-module corpus (camera-modules.mjs) answered through the page's chain: src/kernel/bind/camera.js ->
// the viewport module's `view.camera` (WASM, cc-view page/slots/camera_modules.rs), compared with the JS answers by
// PORT-FULL.md line 1 (numbers 1e-5, keys exact, generated ids as `<collection>-#n`) and line 2 (texts byte for
// byte). Also times the JS modules and the kernel on the same inputs.
//
//   node camera-replay.mjs <camera-modules.jsonl> [<viewport dir: cc_viewport.js + cc_viewport_bg.wasm>]
// Without a viewport dir the committed page module (src/kernel/viewport/) answers.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const [file, viewportDir] = process.argv.slice(2);
if (!file) { console.error("usage: node camera-replay.mjs <camera-modules.jsonl> [<viewport dir>]"); process.exit(2); }

const slot = await import(resolve(ROOT, "src/kernel/bind/camera.js"));
if (viewportDir) {
	const glue = await import(pathToFileURL(resolve(viewportDir, "cc_viewport.js")).href);
	glue.initSync({ module: readFileSync(resolve(viewportDir, "cc_viewport_bg.wasm")) });
	let id = 0;
	const view = (method, params = {}) => {
		const response = JSON.parse(glue.call(JSON.stringify({ id: ++id, method, params })));
		if (response?.ok) return response.result;
		throw new Error(response?.error?.message ?? "no answer");
	};
	slot.useCameraKernel({ view });
}
if (!slot.cameraKernelState().kernel) { console.error(`the kernel does not answer: ${slot.cameraKernelState().reason}`); process.exit(1); }

const cuts = await import(resolve(ROOT, "src/cuts.js"));
const move = await import(resolve(ROOT, "src/camera-move.js"));
const lens = await import(resolve(ROOT, "src/shot-lens.js"));
const JS = { ...cuts, ...move, ...lens, interpolateFraming: (a, b, an, t, fb) => move.interpolateFraming(a, b, an, t, undefined, fb) };

/** An id the oracle rewrites (`<kind>-#<n>`, `<kind>-<6+ of [0-9a-z]>-<digits>`): its kind, or null. */
function idKind(token) {
	const m = /^([a-z][a-z-]*)-(?:#\d+|[0-9a-z]{6,}-\d+)$/.exec(token);
	return m ? m[1] : null;
}
/** Every id token renamed `<kind>-#<n>` by first appearance, objects walked in sorted key order. */
function canon(value, seen = new Map()) {
	if (typeof value === "number" && !Number.isFinite(value)) return String(value);
	if (typeof value === "string") return value.replace(/[A-Za-z0-9#-]+/g, (token) => {
		const kind = idKind(token);
		if (!kind) return token;
		if (!seen.has(token)) seen.set(token, `${kind}-#${seen.size}`);
		return seen.get(token);
	});
	if (Array.isArray(value)) return value.map((v) => canon(v, seen));
	if (value && typeof value === "object") return Object.fromEntries(Object.keys(value).sort().map((k) => [k, canon(value[k], seen)]));
	return value ?? null;
}
/** PORT-FULL.md line 1: the first difference, or null. */
function differ(a, b, path = "") {
	if (typeof a === "number" && typeof b === "number") return Math.abs(a - b) <= 1e-5 * Math.max(1, Math.abs(a), Math.abs(b)) ? null : `${path}: ${a} vs ${b}`;
	if (Array.isArray(a) && Array.isArray(b)) {
		if (a.length !== b.length) return `${path}: length ${a.length} vs ${b.length}`;
		for (let i = 0; i < a.length; i++) { const d = differ(a[i], b[i], `${path}[${i}]`); if (d) return d; }
		return null;
	}
	if (a && b && typeof a === "object" && typeof b === "object" && !Array.isArray(a) && !Array.isArray(b)) {
		const ka = Object.keys(a), kb = Object.keys(b);
		if (ka.join() !== kb.join()) return `${path}: keys ${ka} vs ${kb}`;
		for (const k of ka) { const d = differ(a[k], b[k], `${path}.${k}`); if (d) return d; }
		return null;
	}
	return a === b ? null : `${path}: ${JSON.stringify(a)} vs ${JSON.stringify(b)}`;
}

/** The JS answer as it crosses JSON: a non-finite number (written "NaN", "Infinity" by the corpus) is null. */
const asJson = (value) => (value === "NaN" || value === "Infinity" || value === "-Infinity" ? null
	: Array.isArray(value) ? value.map(asJson) : value && typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, asJson(v)])) : value);

const lines = readFileSync(file, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
const by = {};
// nullForNonFinite: lines the same once the JS's non-finite numbers are read as JSON carries them (null): the listed
// page behaviour, counted apart from the differences
let same = 0, shown = 0, jsMs = 0, kernelMs = 0, nullForNonFinite = 0;
for (const { fn, args, out } of lines) {
	const row = (by[fn] ??= { calls: 0, same: 0, different: 0 });
	row.calls++;
	let t = performance.now();
	try { JS[fn](...args); } catch { /* the JS answer is the corpus's */ }
	jsMs += performance.now() - t;
	t = performance.now();
	let got;
	try { got = { value: slot.cameraCall(fn, ...args) }; } catch (e) { got = { error: String(e?.message ?? e) }; }
	kernelMs += performance.now() - t;
	const d = differ(canon(got), canon(out));
	if (!d) { row.same++; same++; continue; }
	if (!differ(canon(got), canon(asJson(out)))) { nullForNonFinite++; row.nullForNonFinite = (row.nullForNonFinite ?? 0) + 1; continue; }
	row.different++;
	if (shown++ < 10) console.error(`DIFF ${fn} ${d}`);
}
console.log(JSON.stringify({ calls: lines.length, same, nullForNonFinite, different: lines.length - same - nullForNonFinite, jsMs: +jsMs.toFixed(1), kernelMs: +kernelMs.toFixed(1), by }));
console.log(`CAMERA-MODULES-PAGE ${same} of ${lines.length} same through view.camera`);
