#!/usr/bin/env node
// The page chain of lane page-camera (PORT-BIND.md): every line of the corpus camera-page-record.mjs wrote, called
// through src/kernel/bind/camera.js (the page's functions, the viewport WASM's `view.camera` under them) with the JS's
// own argument forms rebuilt (a compile with `ctx.objectsAt`, `aimAt` callbacks, solids with `hits`, a recorder on a
// stubbed animation frame), and compared with what the JS answered (PORT-FULL.md line 1: numbers 1e-5, keys exact).
//
//   node camera-page-replay.mjs <corpus dir>
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createInterface } from "node:readline";
import { createReadStream } from "node:fs";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const page = await import(resolve(ROOT, "src/kernel/bind/camera.js"));
const { solidsOf } = await import(resolve(ROOT, "src/solid-shape.js"));
const dir = process.argv[2];
if (!dir) { console.error("usage: node camera-page-replay.mjs <corpus dir>"); process.exit(2); }
if (!page.cameraKernelState().kernel) { console.error(page.cameraKernelState().reason); process.exit(1); }

const subjects = new Map();
for await (const line of createInterface({ input: createReadStream(join(dir, "subjects.jsonl")) })) {
	if (!line) continue;
	const row = JSON.parse(line), bytes = Buffer.from(row.P, "base64"), nums = new Float64Array(bytes.buffer, bytes.byteOffset, bytes.length / 8);
	let k = 0;
	const frames = row.counts.map(n => { const P = Array.from({ length: n }, (_, j) => [nums[k + 3 * j], nums[k + 3 * j + 1], nums[k + 3 * j + 2]]); k += 3 * n; return { s: { P } }; });
	const boxes = row.boxAt.map(i => row.boxSets[i]);
	subjects.set(row.key, { f0: row.f0, frames, ctx: { objectsAt: f => boxes[Math.max(0, Math.min(boxes.length - 1, f - row.f0))] }, solids: row.records ? solidsOf(row.records) : null });
}
const unNaN = v => (v === "NaN" ? NaN : v === "Infinity" ? Infinity : v === "-Infinity" ? -Infinity : Array.isArray(v) ? v.map(unNaN) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, unNaN(x)])) : v);
const frames = r => Array.from({ length: r.$frames[1] - r.$frames[0] + 1 }, (_, k) => r.$frames[0] + k);
// the widened corpus carries its records: the page answers with their real solids; the recorded corpus crossed no
// solid's box (count.json solidCalls 0): a solid the kernel asks about there fails loudly
const solidsFor = (key, names) => subjects.get(key).solids ?? Object.fromEntries(names.map(id => [id, { hits: () => { throw new Error(`the page was asked for solid ${id}`); } }]));
let asked = 0;
const counted = solids => Object.fromEntries(Object.entries(solids).map(([id, s]) => [id, { hits: (...a) => { asked++; return s.hits(...a); } }]));

function runPerformance(steps) {
	let clock = 0, framing = null, tick = null;
	globalThis.requestAnimationFrame = f => { tick = f; return 1; };
	globalThis.cancelAnimationFrame = () => { tick = null; };
	const walk = page.createCameraPerformance({ now: () => clock, sample: () => framing });
	return steps.map(step => {
		clock = step.now;
		framing = step.framing ?? null;
		if (step.op === "start") return walk.start(step.range);
		if (step.op === "tick") { const f = tick; tick = null; f?.(); return walk.active; }
		if (step.op === "stop") return walk.stop();
		if (step.op === "cancel") { walk.cancel(); return null; }
		return walk.active;
	});
}
function runTake(take, steps) {
	const rail = page.createRailTake(take), shown = [];
	let samples = [], done = null;
	for (const step of steps) {
		if (step.op === "move") { rail.move(step.dx, step.dy); continue; }
		const answer = rail.tick(step.local, take.fps);
		if (answer.done === "discarded") { done = "discarded"; break; }
		shown.push([answer.shown.yaw, answer.shown.pitch]);
		if (answer.done === "saved") { done = "saved"; samples = answer.samples; break; }
	}
	if (done !== "saved") samples = rail.samples();
	rail.end();
	return { shown, samples, done };
}

function same(a, b) {
	if (typeof a === "number" && typeof b === "number") return (Number.isNaN(a) && Number.isNaN(b)) || a === b || (Number.isFinite(a) && Number.isFinite(b) && Math.abs(a - b) <= 1e-5 * Math.max(1, Math.abs(a), Math.abs(b)));
	if (Array.isArray(a) || Array.isArray(b)) return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((x, i) => same(x, b[i]));
	if (a && b && typeof a === "object" && typeof b === "object") {
		const ka = Object.keys(a).sort(), kb = Object.keys(b).sort();
		return ka.length === kb.length && ka.every((k, i) => k === kb[i] && same(a[k], b[k]));
	}
	return a === b;
}

const answers = [], by = {}, shownDiffs = [];
let lineNo = 0, timeMs = 0;
for await (const line of createInterface({ input: createReadStream(join(dir, "calls.jsonl")) })) {
	if (!line) continue;
	const row = JSON.parse(line), args = row.args;
	answers.push(row.out);
	lineNo++;
	let call;
	switch (row.fn) {
		case "travelSpan": call = () => page.travelSpan(subjects.get(args[0].$out), frames(args[1])); break;
		case "planTravel": {
			const { aims, solids: s, ...rest } = unNaN(args[2]);
			call = () => page.planTravel(subjects.get(args[0].$out), frames(args[1]), { ...rest, solids: counted(solidsFor(args[0].$out, s.$solids)), ...(aims ? { aimAt: f => aims[f] ?? undefined } : {}) });
			break;
		}
		case "travelTrack": {
			const a = unNaN(args[0]), table = a.aimAt;
			call = () => page.travelTrack({ ...a, aimAt: (id, f) => table[`${id}|${f}`] ?? undefined });
			break;
		}
		case "travelChecks": {
			const cams = unNaN(answers[args[1].$line].value);
			call = () => page.travelChecks(subjects.get(args[0].$out), cams, { aspect: args[2].aspect, solids: counted(solidsFor(args[0].$out, args[2].solids.$solids)) });
			break;
		}
		case "framingFromCamera": call = () => page.framingFromCamera(...unNaN(args)); break;
		case "cameraPerformanceKeys": call = () => page.cameraPerformanceKeys(...unNaN(args)); break;
		case "cameraPerformanceRun": call = () => runPerformance(unNaN(args[0])); break;
		case "railTakeRun": call = () => runTake(unNaN(args[0]), unNaN(args[1])); break;
		default: throw new Error(`no page call for ${row.fn}`);
	}
	let out;
	const t0 = performance.now();
	try { out = { value: unNaN(JSON.parse(JSON.stringify(call() ?? null, (k, v) => (typeof v === "number" && !Number.isFinite(v) ? String(v) : v)))) }; } catch (e) { out = { error: String(e?.message ?? e) }; }
	timeMs += performance.now() - t0;
	const ok = same(out, unNaN(row.out));
	const entry = (by[row.fn] ??= { calls: 0, same: 0, different: 0 });
	entry.calls++;
	if (ok) entry.same++;
	else { entry.different++; if (shownDiffs.length < 8) shownDiffs.push({ line: lineNo, fn: row.fn, got: JSON.stringify(out).slice(0, 300), js: JSON.stringify(row.out).slice(0, 300) }); }
}
for (const d of shownDiffs) console.log("DIFF", JSON.stringify(d));
const all = Object.values(by).reduce((s, e) => s + e.calls, 0), same_ = Object.values(by).reduce((s, e) => s + e.same, 0);
console.log(JSON.stringify({ by, timeMs: +timeMs.toFixed(1), kernelCalls: page.cameraKernelState().calls, solidsAsked: asked }));
console.log(`PAGE-CAMERA-KERNEL PAGE ${same_} of ${all} same through view.camera`);
