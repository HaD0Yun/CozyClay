#!/usr/bin/env node
// Compares two screen oracle outputs case by case (JS against JS for the proof, JS against the Rust port's replay).
//
// "The same" (PORT-FULL.md pass line 1, 2 and 6): numbers within |a - b| <= tol * max(1, |a|, |b|) (tol 1e-5), NaN
// only with NaN, infinities exactly; strings, booleans and null exactly; objects the same set of keys (an undefined
// field is an absent one; key order is not compared); arrays the same length, item by item. A case is the same when
// its setup, start state, draws and every step's state and in-drag camera moves are the same.
//
// `--part <name>` compares one part only, so a lane measures what it ports before the whole exists:
//   camera     every camera field (state.cameras.*, moves, draws[].cameras, draws[].exportCamera)
//   selection  state.selection, state.handles, state.charHandles, pathPointIndex, objectPathOwnerId
//   doc        state.doc and state.history (the document a gesture leaves and the undo depths)
//   draw       draws[] and steps[].draw without cameras and materials: items, lights, background, fog
//   materials  the items' materials only (the picture group's part)
//   all        everything (default) but `pointerLocked` (the JS page's, recorded for the record)
//
// Left out of every comparison, because the JS original does not give them the same on two runs of the same case
// (measured: oracle proof, PORT-screen.md): the hidden shot camera's `aspect` and `projection` while the editor view is
// shown (`cameras.shot` of a state or a draw; the render loop sets them for whichever pane it drew last). The shot
// camera's pose, the active camera and the export camera at a frame are compared.
//
// Usage: node compare.mjs <out a> <out b> [--part all] [--tol 1e-5] [--report file.json]
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [a, b] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const tol = Number(opt("--tol", 1e-5)), part = opt("--part", "all"), reportFile = opt("--report", null);
if (!a || !b) { console.error("usage: node compare.mjs <out a> <out b> [--part camera|selection|doc|draw|all] [--tol 1e-5] [--report f]"); process.exit(2); }

/** First difference between x and y as { path, a, b }, or null. */
export function diff(x, y, path = "", t = tol) {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : { path, a: x, b: y };
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : { path, a: x, b: y };
		return Math.abs(x - y) <= t * Math.max(1, Math.abs(x), Math.abs(y)) ? null : { path, a: x, b: y };
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : { path, a: x, b: y };
	if (Array.isArray(x) !== Array.isArray(y)) return { path, a: "array/object", b: "object/array" };
	if (Array.isArray(x)) {
		if (x.length !== y.length) return { path: `${path}.length`, a: x.length, b: y.length };
		for (let i = 0; i < x.length; i++) { const d = diff(x[i], y[i], `${path}[${i}]`, t); if (d) return d; }
		return null;
	}
	const kx = Object.keys(x).filter(k => x[k] !== undefined).sort(), ky = Object.keys(y).filter(k => y[k] !== undefined).sort();
	if (kx.join("\u0000") !== ky.join("\u0000")) return { path: `${path}{keys}`, a: kx.filter(k => !ky.includes(k)), b: ky.filter(k => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`, t); if (d) return d; }
	return null;
}

const STATE_PARTS = {
	camera: ["cameras", "activeIs", "lookThroughShot"],
	selection: ["selection", "handles", "charHandles", "pathPointIndex", "objectPathOwnerId"],
	doc: ["doc", "history"],
};
const pickKeys = (o, keys) => (o && typeof o === "object" ? Object.fromEntries(keys.filter(k => k in o).map(k => [k, o[k]])) : o);
const DRAW_KEYS = ["items", "lights", "background", "fog"];
const withoutCameras = (d) => (d && typeof d === "object" ? { ...pickKeys(d, DRAW_KEYS), items: d.items?.map(({ materials, ...rest }) => rest) } : d);
const materialsOf = (d) => (d && typeof d === "object" ? { ...pickKeys(d, DRAW_KEYS), items: d.items?.map(({ materials }) => ({ materials })) } : d);
const camerasOf = (d) => (d && typeof d === "object" ? { cameras: d.cameras, exportCamera: d.exportCamera } : d);

/** A copy without the fields the JS itself does not repeat (above). */
export function strip(value, key = "") {
	if (!value || typeof value !== "object") return value;
	if (Array.isArray(value)) return value.map(v => strip(v));
	const out = {};
	for (const [k, v] of Object.entries(value)) {
		if (key === "cameras" && k === "shot" && v && typeof v === "object") { const { aspect, projection, ...rest } = v; out[k] = strip(rest); continue; }
		out[k] = strip(v, k);
	}
	return out;
}

const dropLock = (state) => { if (!state || typeof state !== "object") return state; const { pointerLocked, ...rest } = state; return rest; };

/** The parts of a case output that `part` compares. */
export function view(raw, which = part) {
	const out = strip(raw);
	if (which === "all") return { ...out, start: dropLock(out.start), steps: out.steps?.map(s => ({ ...s, state: dropLock(s.state) })) };
	if (which === "materials") return { draws: out.draws?.map(materialsOf), steps: out.steps?.map(s => (s.draw ? materialsOf(s.draw) : null)) };
	if (which === "draw") return { draws: out.draws?.map(withoutCameras), steps: out.steps?.map(s => (s.draw ? withoutCameras(s.draw) : null)) };
	if (which === "camera") return { start: pickKeys(out.start, STATE_PARTS.camera), draws: out.draws?.map(camerasOf), steps: out.steps?.map(s => ({ state: pickKeys(s.state, STATE_PARTS.camera), moves: s.moves, draw: s.draw ? camerasOf(s.draw) : null })) };
	const keys = STATE_PARTS[which];
	if (!keys) throw new Error(`unknown part ${which}`);
	return { start: pickKeys(out.start, keys), steps: out.steps?.map(s => ({ state: pickKeys(s.state, keys) })) };
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const names = readdirSync(a).filter(n => n.endsWith(".json") && !n.startsWith("log-")).sort();
	const rows = [];
	let same = 0, different = 0, missing = 0;
	for (const name of names) {
		if (!existsSync(join(b, name))) { missing++; rows.push({ id: name, missing: true }); continue; }
		const x = JSON.parse(readFileSync(join(a, name), "utf8")), y = JSON.parse(readFileSync(join(b, name), "utf8"));
		const d = diff(view(x), view(y));
		if (d) { different++; rows.push({ id: name, first: d }); } else same++;
	}
	const extra = readdirSync(b).filter(n => n.endsWith(".json") && !n.startsWith("log-") && !names.includes(n)).length;
	console.log(`cases ${names.length}: same ${same}, different ${different}, missing ${missing}, extra ${extra} (part ${part}, tol ${tol})`);
	for (const r of rows.slice(0, 20)) console.log(`  ${r.id}: ${r.missing ? "missing" : `${r.first.path} ${JSON.stringify(r.first.a)?.slice(0, 120)} vs ${JSON.stringify(r.first.b)?.slice(0, 120)}`}`);
	if (reportFile) writeFileSync(reportFile, JSON.stringify({ part, tol, same, different, missing, extra, rows }, null, 1));
	process.exitCode = different || missing ? 1 : 0;
}
