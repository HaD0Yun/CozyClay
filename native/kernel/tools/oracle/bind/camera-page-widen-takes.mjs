#!/usr/bin/env node
// Widens the page-camera measure past the recorded takes: generated edge inputs for camera-performance.js
// (cameraPerformanceKeys over long takes and bad ranges, framingFromCamera, the walk recorder step by step) and the
// rail take of use-rail-recording.jsx (no smoothing, odd fps, skipped, repeated and backward frames), each answered by
// the JS original and by the page's functions over the kernel (src/kernel/bind/camera.js). The JS originals were
// deleted once bound: CC_JS_ROOT names a checkout that still holds src/camera-performance.js.
// Usage: CC_JS_ROOT=<base checkout> node camera-page-widen-takes.mjs [count] [seed]
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const JS = process.env.CC_JS_ROOT ? resolve(process.env.CC_JS_ROOT) : ROOT;
const js = await import(resolve(JS, "src/camera-performance.js"));
const { smoothAim } = await import(resolve(ROOT, "src/rail-aim-feel.js"));
const page = await import(resolve(ROOT, "src/kernel/bind/camera.js"));
const count = Number(process.argv[2] ?? 400);
let seed = Number(process.argv[3] ?? 11);
const rnd = () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t ^= t + Math.imul(t ^ (t >>> 7), 61 | t); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = list => list[Math.floor(rnd() * list.length)];
const framing = () => ({ pos: { x: rnd() * 8 - 4, y: rnd() * 3, z: rnd() * 8 - 4 }, yaw: rnd() * 6 - 3, pitch: rnd() - 0.5, fovDeg: 20 + rnd() * 60 });

function same(a, b) {
	if (typeof a === "number" && typeof b === "number") return (Number.isNaN(a) && Number.isNaN(b)) || a === b || (Number.isFinite(a) && Number.isFinite(b) && Math.abs(a - b) <= 1e-5 * Math.max(1, Math.abs(a), Math.abs(b)));
	if (Array.isArray(a) || Array.isArray(b)) return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((x, i) => same(x, b[i]));
	if (a && b && typeof a === "object" && typeof b === "object") {
		const ka = Object.keys(a), kb = Object.keys(b);
		return ka.length === kb.length && ka.every((k, i) => k === kb[i] && same(a[k], b[k]));
	}
	return a === b;
}
const answer = f => { try { return { out: f() }; } catch (error) { return { error: String(error?.message ?? error) }; } };

function keysCase() {
	// half the takes valid and long (past the 600-key retime), half at the edges of the range checks
	const valid = rnd() < 0.5;
	const n = valid ? pick([599, 600, 601, 900, 1500, 3000]) : pick([0, 1, 2, 5, 40, 600]);
	const fps = valid ? pick([24, 30, 60, 12.5]) : pick([24, 0, -1, NaN, undefined]);
	const startFrame = valid ? pick([0, 10, 100]) : pick([0, 10, 3.5, NaN, undefined]);
	const endFrame = (valid ? pick([700, 2000, 5000]) : pick([0, 48, 5, undefined])) + (Number.isFinite(startFrame) ? startFrame : 0);
	const span = valid ? 30 + rnd() * 90 : rnd() * 40;
	const samples = Array.from({ length: n }, () => {
		const kind = rnd();
		if (kind < 0.03) return null;
		if (kind < 0.06) return { seconds: NaN, framing: framing() };
		if (kind < 0.09) return { seconds: rnd() * span };
		return { seconds: rnd() < 0.05 ? -rnd() : rnd() * span, framing: framing() };
	}).sort((a, b) => (a?.seconds ?? 0) - (b?.seconds ?? 0));
	const args = [rnd() < 0.03 ? null : samples, { startFrame, endFrame, ...(fps === undefined ? {} : { fps }) }];
	return { fn: "cameraPerformanceKeys", js: answer(() => js.cameraPerformanceKeys(...args)), page: answer(() => page.cameraPerformanceKeys(...args)) };
}

function framingCase() {
	const bad = () => pick([1, 1, 1, NaN, Infinity]);
	const camera = rnd() < 0.1 ? null : { position: { x: rnd() * bad(), y: rnd(), z: rnd() }, fov: 40 * bad() };
	const look = rnd() < 0.1 ? null : { yaw: rnd() * bad(), pitch: rnd() };
	return { fn: "framingFromCamera", js: answer(() => js.framingFromCamera(camera, look)), page: answer(() => page.framingFromCamera(camera, look)) };
}

function performanceCase() {
	const steps = [];
	const n = 1 + Math.floor(rnd() * 40);
	let clock = rnd() * 100;
	for (let k = 0; k < n; k++) {
		clock += pick([0, 1 / 60, 1 / 24, 0.5, -0.1]);
		const op = pick(["start", "tick", "tick", "tick", "stop", "cancel", "tick"]);
		steps.push({ op, now: clock, framing: rnd() < 0.1 ? null : framing(), range: { startFrame: pick([0, 12]), endFrame: pick([0, 48, 700]), fps: pick([24, 30]) } });
	}
	const run = make => {
		let clock = 0, f = null, tick = null;
		globalThis.requestAnimationFrame = fn => { tick = fn; return 1; };
		globalThis.cancelAnimationFrame = () => { tick = null; };
		const walk = make({ now: () => clock, sample: () => f });
		return steps.map(step => {
			clock = step.now;
			f = step.framing;
			if (step.op === "start") return walk.start(step.range);
			if (step.op === "tick") { const t = tick; tick = null; t?.(); return walk.active; }
			if (step.op === "stop") return walk.stop();
			walk.cancel();
			return walk.active;
		});
	};
	return { fn: "createCameraPerformance", js: answer(() => run(js.createCameraPerformance)), page: answer(() => run(page.createCameraPerformance)) };
}

// use-rail-recording.jsx's take as it was (base: the hook's tick and move), the camera not read
function railJs(take0, steps) {
	const PITCH_LIMIT = 85 * Math.PI / 180;
	const take = { ...take0, yaw: take0.initial.yaw, pitch: take0.initial.pitch, target: { ...take0.initial }, filtered: null, samples: [] };
	const shown = [];
	let done = null;
	for (const step of steps) {
		if (step.op === "move") {
			take.target.yaw -= step.dx * take.perPixel;
			take.target.pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, take.target.pitch - step.dy * take.perPixel));
			continue;
		}
		const local = step.local;
		if (local < take.start || local > take.end) { done = "discarded"; break; }
		const offset = local - take.start;
		const seconds = take.filtered !== null ? (offset - take.filtered) / Math.max(1, take.fps ?? 24) : 0;
		({ yaw: take.yaw, pitch: take.pitch } = smoothAim(take, take.target, seconds, take.smoothing));
		take.filtered = offset;
		const now = { yaw: take.yaw, pitch: take.pitch }, from = take.samples.length - 1, last = take.samples[from] ?? now;
		for (let at = from + 1; at < offset; at += 1) {
			const k = (at - from) / (offset - from);
			take.samples[at] = { yaw: last.yaw + (now.yaw - last.yaw) * k, pitch: last.pitch + (now.pitch - last.pitch) * k };
		}
		take.samples[offset] = now;
		shown.push([take.yaw, take.pitch]);
		if (local === take.end) { done = "saved"; break; }
	}
	return { shown, samples: JSON.parse(JSON.stringify(take.samples)), done };
}
function railPage(take, steps) {
	const rail = page.createRailTake(take), shown = [];
	let samples = null, done = null;
	for (const step of steps) {
		if (step.op === "move") { rail.move(step.dx, step.dy); continue; }
		const a = rail.tick(step.local, take.fps);
		if (a.done === "discarded") { done = "discarded"; break; }
		shown.push([a.shown.yaw, a.shown.pitch]);
		if (a.done === "saved") { done = "saved"; samples = a.samples; break; }
	}
	if (!samples) samples = rail.samples();
	rail.end();
	return { shown, samples, done };
}
function railCase() {
	const start = pick([0, 0, 5, 12]), end = start + pick([1, 10, 48, 200]);
	const take = { initial: { yaw: rnd() * 6 - 3, pitch: rnd() - 0.5 }, perPixel: pick([0.0005, 0.002, 0.01]), smoothing: pick([0, 0.05, 0.2, -1]), start, end, fps: pick([24, 30, 0, 0.5, undefined]) };
	const steps = [];
	let local = start + (rnd() < 0.2 ? Math.floor(rnd() * 5) : 0);
	const n = 2 + Math.floor(rnd() * 80);
	for (let k = 0; k < n; k++) {
		if (rnd() < 0.5) steps.push({ op: "move", dx: (rnd() - 0.5) * 400, dy: (rnd() - 0.5) * 400 });
		steps.push({ op: "tick", local });
		local += pick([1, 1, 1, 0, 2, 3, 7, -2]);
		if (rnd() < 0.02) local = end;
	}
	if (rnd() < 0.5) steps.push({ op: "tick", local: end });
	return { fn: "railTake", js: answer(() => railJs(take, steps)), page: answer(() => railPage(take, steps)) };
}

const by = {}, firsts = {};
for (let k = 0; k < count; k++) {
	for (const make of [keysCase, framingCase, performanceCase, railCase]) {
		const { fn, js: a, page: b } = make();
		const e = (by[fn] ??= { calls: 0, same: 0, different: 0 });
		e.calls++;
		if (a.error) e.errors = (e.errors ?? 0) + 1; else if (Array.isArray(a.out) && a.out.length >= 600) e.long = (e.long ?? 0) + 1;
		if (same(a, b)) e.same++;
		else { e.different++; firsts[fn] ??= { js: JSON.stringify(a).slice(0, 300), page: JSON.stringify(b).slice(0, 300) }; }
	}
}
console.log(JSON.stringify({ by }, null, 1));
for (const [fn, d] of Object.entries(firsts)) console.log(`first difference ${fn}:\n  js   ${d.js}\n  page ${d.page}`);
const all = Object.values(by).reduce((s, e) => s + e.calls, 0), same_ = Object.values(by).reduce((s, e) => s + e.same, 0);
console.log(`PAGE-CAMERA-KERNEL WIDEN-TAKES ${same_} of ${all} same through view.camera`);
