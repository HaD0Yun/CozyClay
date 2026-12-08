#!/usr/bin/env node
// Widens the camera-module corpus (camera-modules.mjs) where the recorded documents are thin: seeded random shots
// and framings over the ends of the ranges and the fields few documents carry (a recorded aim take, a rail with its
// head, lens, roll, crane marks and dolly timing, eases, duplicate key frames, half frames, unknown ids, empty and
// unsorted lists), every camera-module function the page binds and the two camera-block functions the editors call.
// Arguments are written as the page sends them (JSON: a non-finite number or a hole is null, a trailing undefined is
// dropped), and the JS is called with what the page's caller holds (NaN stays NaN), so a line shows what the page
// gets back. Same line shape as camera-modules.mjs: { doc, module, fn, args, out }.
//
//   node camera-widen.mjs <out dir> [<calls per function, default 1500>] [<seed, default 24>]
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const cuts = await import(resolve(ROOT, "src/cuts.js"));
const move = await import(resolve(ROOT, "src/camera-move.js"));
const lens = await import(resolve(ROOT, "src/shot-lens.js"));
const block = await import(resolve(ROOT, "src/camera-block.js"));
const [outDir, perArg, seedArg] = process.argv.slice(2);
if (!outDir) { console.error("usage: node camera-widen.mjs <out dir> [<calls per function>] [<seed>]"); process.exit(2); }
const PER = Number(perArg) || 1500;

let seed = Number(seedArg) || 24;
const rand = () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = (list) => list[Math.floor(rand() * list.length)];
const chance = (p) => rand() < p;
const between = (lo, hi) => lo + (hi - lo) * rand();
const int = (lo, hi) => Math.floor(between(lo, hi + 1));
const odd = () => pick([NaN, Infinity, -Infinity, null, undefined, "12", true, -0, 0.5, 2.5, -2.5, 1e9]);
const frame = (fc = 120) => (chance(0.12) ? odd() : chance(0.2) ? between(-5, fc + 5) : int(-3, fc + 3));

const fresh = /\b([a-z][a-z-]*)-[0-9a-z]{6,}-(\d+)\b/g;
function stable(value) {
	const seen = new Map();
	const text = JSON.stringify(value === undefined ? null : value, (k, v) => (typeof v === "number" && !Number.isFinite(v) ? String(v) : v));
	return JSON.parse(text.replace(fresh, (m, kind) => { if (!seen.has(m)) seen.set(m, `${kind}-#${seen.size}`); return seen.get(m); }));
}
/** The arguments as src/kernel/bind/camera.js sends them. */
function sent(args) {
	const list = [...args];
	while (list.length && list[list.length - 1] === undefined) list.pop();
	return JSON.parse(JSON.stringify(list));
}
const lines = [];
// The JS answers the arguments as they arrive in the kernel (the JSON form), so both sides read the same values. Where
// the caller's own values (NaN, undefined inside) give the JS another answer, the call is counted under `transport`:
// what crossing as JSON changes before the kernel sees it (the lane's listed behaviour 3).
const transport = {};
const answer = (f, args) => { try { return { value: stable(f(...args)) }; } catch (e) { return { error: String(e?.message ?? e) }; } };
const call = (module, fn, f, args) => {
	const json = sent(args);
	const out = answer(f, structuredClone(json));
	if (JSON.stringify(answer(f, args)) !== JSON.stringify(out)) transport[fn] = (transport[fn] ?? 0) + 1;
	lines.push(JSON.stringify({ doc: "widen", module, fn, args: json, out }));
};

const angle = () => (chance(0.1) ? pick([Math.PI / 2, -Math.PI / 2, Math.PI, 0]) : between(-Math.PI, Math.PI));
function framing() {
	const f = { pos: { x: between(-8, 8), y: chance(0.1) ? pick([0, 1.2, 1.5]) : between(0.1, 5), z: between(-8, 8) }, yaw: angle(), pitch: chance(0.08) ? pick([Math.PI / 2, -Math.PI / 2]) : between(-1.2, 1.2), fovDeg: chance(0.1) ? pick([10, 90, 120]) : between(15, 75) };
	if (chance(0.25)) f.rollDeg = pick([0, between(-40, 40), 180]);
	if (chance(0.15)) f.focalMm = int(12, 200);
	if (chance(0.1)) f.sensorId = pick(["super35", "fullFrame", "unknown"]);
	if (chance(0.05)) delete f.pos;
	return f;
}
/** A framing moved from `a` so classifyMove meets each of its branches. */
function moved(a) {
	const b = structuredClone(a); b.pos ??= { x: 0, y: 1.5, z: 3 };
	switch (int(0, 8)) {
		case 0: break;
		case 1: b.fovDeg = Math.max(5, b.fovDeg + pick([-25, 25])); break;
		case 2: b.yaw += pick([-0.6, 0.6]); break;
		case 3: b.pitch += pick([-0.5, 0.5]); break;
		case 4: { const k = pick([0.5, 1.6]); b.pos.x *= k; b.pos.z *= k; b.fovDeg = Math.min(120, Math.max(5, b.fovDeg / k)); break; }
		case 5: { const t = pick([0.6, -0.9, 2]); const x = b.pos.x; b.pos.x = x * Math.cos(t) + b.pos.z * Math.sin(t); b.pos.z = -x * Math.sin(t) + b.pos.z * Math.cos(t); break; }
		case 6: b.pos.y += pick([-1, 1.5]); break;
		case 7: b.pos.x *= pick([0.6, 1.5]); b.pos.z *= pick([0.6, 1.5]); break;
		default: b.pos.x += between(-0.3, 0.3); b.pos.z += between(-0.3, 0.3);
	}
	return b;
}
function cameraBlock() {
	if (chance(0.2)) return pick([null, undefined, {}, "rail", 3]);
	const c = { mode: pick(["keys", "follow", "rail", "orbit", undefined]) };
	if (chance(0.5)) c.followCam = { distance: between(1, 6), ...(chance(0.5) ? { height: between(0.5, 3) } : {}), ...(chance(0.2) ? { extra: 1 } : {}) };
	if (chance(0.6)) c.cameraRail = chance(0.1) ? "x" : Array.from({ length: int(0, 5) }, () => ({ x: between(-5, 5), z: between(-5, 5), ...(chance(0.1) ? { y: 1 } : {}) }));
	if (chance(0.5)) c.railFollow = pick([{ mode: "off" }, { mode: "range", startFrame: int(0, 60), endFrame: int(0, 120) }, { mode: "range", startFrame: -3, endFrame: 4.5 }, { mode: "other" }, null]);
	if (chance(0.4)) c.craneHeight = pick([null, { start: between(0, 3), end: between(0, 3) }, { points: Array.from({ length: int(0, 10) }, () => ({ t: pick([0, 1, between(-0.2, 1.2), NaN]), height: between(-1, 4), ...(chance(0.3) ? { yawDeg: between(-400, 400) } : {}), ...(chance(0.3) ? { pitchDeg: between(-120, 120) } : {}) })) }]);
	if (chance(0.4)) c.dollyTiming = pick([null, { cuts: [], envelopes: [[1, 1]] }, { cuts: [{ t: 0.3, d: 0.2 }, { t: 0.2, d: 0.5 }, { t: 0.6, d: 0.7 }], envelopes: [[1, 2, 3], [0, 1], "x", [5]] }, { cuts: [{ t: between(0, 1), d: between(0, 1) }], envelopes: [Array.from({ length: int(0, 12) }, () => between(-1, 3))] }]);
	if (chance(0.3)) c.aim = pick([{ ids: ["character-a", "", 3, "character-b", "c", "d", "e"], height: 1.2, picked: true }, { ids: [] , point: { x: 1, y: 2, z: 3 } }, { point: { x: 1, y: NaN, z: 3 } }, null]);
	if (chance(0.3)) c.head = pick([null, { yawDeg: between(-400, 400), pitchDeg: between(-200, 200) }, { follow: false, yawDeg: 10, pitchDeg: 120 }, { yawDeg: 0, pitchDeg: 0 }]);
	if (chance(0.3)) c.focalMm = pick([35, -5, 0, "50", 85.5]);
	if (chance(0.3)) c.rollDeg = pick([0, 190, -180, 180, 540, -45.5, "10"]);
	if (chance(0.4)) c.aimTake = pick([null, { startFrame: int(0, 40), samples: Array.from({ length: int(1, 30) }, () => ({ yaw: between(-3, 3), pitch: between(-1, 1), ...(chance(0.1) ? { roll: 1 } : {}) })) }, { startFrame: 2.5, samples: [{ yaw: 0, pitch: 0 }] }, { startFrame: 5, samples: [] }, { startFrame: 28790, samples: Array.from({ length: 20 }, () => ({ yaw: 0, pitch: 0 })) }]);
	if (chance(0.1)) c.extraField = "kept?";
	return c;
}
let idn = 0;
function key(frameAt) {
	const k = { id: chance(0.05) ? pick(["", null, undefined, "dup"]) : `camera-key-k${idn++}`, frame: chance(0.08) ? odd() : frameAt, framing: chance(0.05) ? pick([null, undefined]) : framing() };
	if (chance(0.25)) k.ease = pick(["easeInOut", "linear", "easeIn", "easeOut", "toString", "__proto__", "bounce", null]);
	if (chance(0.05)) k.note = "x";
	return k;
}
function shot(start, end) {
	const s = { id: chance(0.03) ? pick(["dup", ""]) : `shot-s${idn++}`, name: pick(["Shot 1", "  wide ", "", "Close"]), startFrame: start, endFrame: end };
	const n = int(0, 5);
	s.cameraKeys = Array.from({ length: n }, () => key(int(start - 2, end + 2))).sort((a, b) => (chance(0.9) ? a.frame - b.frame : 0));
	if (chance(0.05)) delete s.cameraKeys;
	s.camera = cameraBlock();
	if (chance(0.3)) s.subjectIds = pick([[], ["character-a"], ["character-a", "character-b"], "ab"]);
	if (chance(0.2)) s.optics = { focusDistanceM: between(0.5, 9), fStop: 2.8 };
	if (chance(0.2)) s.review = pick([{ status: "ok" }, null, { notes: ["a"] }]);
	if (chance(0.05)) s.extra = { a: 1 };
	return s;
}
function shots(fc) {
	if (chance(0.04)) return pick([[], null, undefined, "x"]);
	const list = [];
	let at = int(0, 10);
	for (let i = int(1, 5); i > 0 && at < fc; i--) {
		const len = chance(0.1) ? 0 : int(1, 50);
		list.push(shot(at, chance(0.03) ? odd() : at + len));
		at += len + 1 + (chance(0.5) ? int(0, 15) : 0);
	}
	if (chance(0.05)) list.reverse();
	if (chance(0.03) && list.length > 1) list[1].startFrame = list[0].startFrame;
	return list;
}
const idOf = (list) => (Array.isArray(list) && list.length && chance(0.94) ? pick(list).id : pick(["nope", undefined, null, 7]));
const subject = () => (chance(0.1) ? pick([{}, { x: NaN, z: 1 }]) : { x: between(-3, 3), z: between(-3, 3), ...(chance(0.3) ? { rot: between(-3, 3) } : {}), ...(chance(0.2) ? { height: between(0.5, 2.5) } : {}) });
const anchor = () => (chance(0.3) ? { from: subject(), to: subject() } : subject());
const filmback = () => (chance(0.2) ? pick([{}, undefined]) : { sensorId: pick(["super35", "fullFrame", "imax", undefined, "x"]), aspectRatio: pick([16 / 9, 2.39, 1, 4 / 3, undefined, 0]) });

for (let i = 0; i < PER; i++) {
	const fc = chance(0.1) ? pick([1, 2, 0, NaN, 40.5]) : int(20, 400);
	const list = shots(Number.isFinite(fc) ? fc : 120);
	const fr = framing();
	call("cuts.js", "createShot", cuts.createShot, chance(0.2) ? [] : [pick(["A", "  b ", "", 3, undefined]), frame(fc), chance(0.3) ? undefined : frame(fc), chance(0.2) ? undefined : Array.from({ length: int(0, 4) }, () => key(int(-5, 80))), chance(0.3) ? undefined : cameraBlock()]);
	call("cuts.js", "initialShots", cuts.initialShots, []);
	call("cuts.js", "shotIndexAtFrame", cuts.shotIndexAtFrame, [list, frame(fc)]);
	call("cuts.js", "shotAtFrame", cuts.shotAtFrame, [list, frame(fc)]);
	call("cuts.js", "cameraAtFrame", cuts.cameraAtFrame, [list, anchor(), frame(fc), filmback()]);
	const target = Array.isArray(list) && list.length ? pick(list) : null;
	const inside = target && Number.isFinite(target.startFrame) && Number.isFinite(target.endFrame) ? int(target.startFrame - 1, target.endFrame + 1) : frame(fc);
	call("cuts.js", "cutAtFrame", cuts.cutAtFrame, [list, idOf(list), chance(0.8) ? inside + (chance(0.2) ? 0.5 : 0) : frame(fc), chance(0.9) ? fr : null]);
	call("cuts.js", "addShotAtFrame", cuts.addShotAtFrame, [list, frame(fc), fc, chance(0.85) ? fr : null, chance(0.6) ? undefined : pick([1, 10.4, 0, -3, NaN, 400])]);
	call("cuts.js", "appendShotGrowingTake", cuts.appendShotGrowingTake, [list, fc, chance(0.85) ? fr : null, pick([fc + 200, fc, 0, NaN, undefined, 1e6])]);
	call("cuts.js", "resizeShot", cuts.resizeShot, [list, idOf(list), pick(["start", "end", "end", "start", "middle"]), chance(0.8) ? inside + int(-12, 12) : frame(fc), fc]);
	call("cuts.js", "removeShot", cuts.removeShot, [list, idOf(list)]);
	call("cuts.js", "renameShot", cuts.renameShot, [list, idOf(list), pick(["New", "  x  ", "", null, 5, "Shot 1"])]);
	call("cuts.js", "reorderShot", cuts.reorderShot, [list, idOf(list), chance(0.8) ? inside + int(-30, 30) : frame(fc), fc]);
	call("cuts.js", "duplicateShot", cuts.duplicateShot, [list, idOf(list), pick([fc, fc * 2, fc + 0.5, NaN, 1])]);
	const keys = target?.cameraKeys ?? [];
	if (Array.isArray(keys)) {
		call("cuts.js", "moveCameraKey", cuts.moveCameraKey, [keys, idOf(keys), chance(0.3) && keys.length ? pick(keys).frame : pick([int(-3, 90), 4.5, NaN, null])]);
		call("cuts.js", "removeCameraKey", cuts.removeCameraKey, [keys, idOf(keys)]);
		const sorted = keys.filter((k) => k.framing && Number.isFinite(k.frame)).sort((a, b) => a.frame - b.frame);
		call("camera-move.js", "cameraMoveAt", move.cameraMoveAt, [sorted, anchor(), sorted.length && chance(0.8) ? between(sorted[0].frame - 2, sorted.at(-1).frame + 2) : frame(fc), filmback()]);
	}
	if (target || chance(0.1)) call("shot-lens.js", "shotWithLens", lens.shotWithLens, [target, chance(0.5) && keys?.length ? pick(keys).frame : frame(fc), pick([30, 42.5, NaN, undefined]), pick([50, undefined, -1, 0])]);
	call("camera-move.js", "cameraPresetFraming", move.cameraPresetFraming, [pick(["mocapLocomotion", "mocapInteraction", "nope", "toString", undefined]), chance(0.2) ? undefined : subject(), filmback()]);
	const cap = framing(); if (!cap.pos) cap.pos = { x: 1, y: 2, z: 3, w: 4 };
	call("camera-move.js", "captureFraming", move.captureFraming, [chance(0.3) ? { ...cap, rollDeg: pick([0, 5, NaN, undefined, -0]) } : cap]);
	const a = framing(); a.pos ??= { x: 2, y: 1.5, z: 4 }; const b = moved(a);
	const opts = chance(0.2) ? undefined : { durationS: pick([3, 0, 0.05, 10, undefined]), height: pick([undefined, 1.2, 2]), sensorId: pick([undefined, "super35", "fullFrame"]), aspectRatio: pick([undefined, 2.39, 16 / 9]) };
	const subj = subject();
	call("camera-move.js", "classifyMove", move.classifyMove, [a, b, subj, opts]);
	let seg = null; try { seg = move.classifyMove(a, b, subj, opts); } catch { /* the call above recorded it */ }
	if (seg) call("camera-move.js", "moveSlate", move.moveSlate, [seg]);
	const segs = []; for (let n = int(0, 4); n > 0; n--) { const p = framing(); p.pos ??= { x: 1, y: 1, z: 3 }; try { segs.push(move.classifyMove(p, moved(p), subject(), opts)); } catch { /* skip */ } }
	call("camera-move.js", "moveSequenceSlate", move.moveSequenceSlate, [segs]);
	call("camera-move.js", "moveSequencePhrase", move.moveSequencePhrase, [segs]);
	const t = chance(0.2) ? pick([-0.5, 0, 1, 1.5, NaN]) : rand();
	call("camera-move.js", "interpolateFraming", (x, y, an, tt, fb) => move.interpolateFraming(x, y, an, tt, undefined, fb), [a, b, anchor(), t, filmback()]);
	call("camera-move.js", "shortestArc", move.shortestArc, [between(-20, 20), between(-20, 20)]);
	call("camera-move.js", "easeInOut", move.easeInOut, [between(-1, 2)]);
	const cb = cameraBlock();
	call("camera-block.js", "createCameraBlock", block.createCameraBlock, [cb]);
	call("camera-block.js", "updateCameraBlock", block.updateCameraBlock, [cb, chance(0.2) ? pick([undefined, null, 3]) : cameraBlock()]);
}
// the ends of ranges, once each
for (const a of [0, Math.PI, -Math.PI, 2 * Math.PI, 3 * Math.PI, -3 * Math.PI, 1e-12, 1e6, -0]) for (const b of [0, Math.PI, -Math.PI, 7, -0]) call("camera-move.js", "shortestArc", move.shortestArc, [a, b]);
for (const t of [0.5, 0.4999999, 0.5000001, -1e9, 1e9]) call("camera-move.js", "easeInOut", move.easeInOut, [t]);

mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, "camera-widen.jsonl"), lines.join("\n") + "\n");
const by = {}; for (const l of lines) { const { fn, out } = JSON.parse(l); by[fn] = by[fn] ?? { calls: 0, errors: 0 }; by[fn].calls++; if (out.error) by[fn].errors++; }
writeFileSync(join(outDir, "camera-widen-count.json"), JSON.stringify({ calls: lines.length, by, transport }, null, 1));
console.log(JSON.stringify({ calls: lines.length, by, transport }));
