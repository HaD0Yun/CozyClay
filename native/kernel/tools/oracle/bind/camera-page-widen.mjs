#!/usr/bin/env node
// A widened corpus for lane page-camera's travel calls (PORT-BIND.md): seeded generated scenes where subjects walk past
// round primitives (sphere, cylinder, cone, capsule), so sight lines cross boxes whose drawn solid (solid-shape.js)
// lets some of them through, which no recorded scene did. Same files and line forms as camera-page-record.mjs; a
// `$solids` argument also carries the answers the JS's solids gave (`hits: [[id, frame, eye, p, hit]...]`), and each
// subjects line carries the records (`records`) the page builds the solids from.
//
//   node camera-page-widen.mjs <out dir> <scenes> <seed>
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
// the JS originals (src/camera-travel.js, src/camera-performance.js) were deleted once bound: CC_JS_ROOT names a
// checkout of the base (148f70a2) that still has them
const JS = process.env.CC_JS_ROOT ? resolve(process.env.CC_JS_ROOT) : ROOT;
const travel = await import(resolve(JS, "src/camera-travel.js"));
const { solidsOf } = await import(resolve(ROOT, "src/solid-shape.js"));
const { FRAMING_ANGLES, FRAMING_FRACTIONS, FRAMING_LEVELS } = await import(resolve(ROOT, "src/studio-agent-commands.js"));
const { focalMmToFov } = await import(resolve(ROOT, "src/shot.js"));
const { defaultRailRange } = await import(resolve(ROOT, "src/camera-rail-schedule.js"));

const [outDir, countText = "40", seedText = "7"] = process.argv.slice(2);
if (!outDir) { console.error("usage: node camera-page-widen.mjs <out dir> <scenes> <seed>"); process.exit(2); }
let seed = Number(seedText);
const rand = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const FPS = 24, DEG = Math.PI / 180, aspect = 16 / 9;
const plain = value => JSON.parse(JSON.stringify(value === undefined ? null : value, (k, v) => (typeof v === "number" && !Number.isFinite(v) ? String(v) : v)));
const body = (x, z) => [0, 0.4, 0.9, 1.3, 1.7].flatMap(y => [[x - 0.2, y, z], [x + 0.2, y, z], [x, y, z - 0.1]]);
const subjects = [], calls = [];
let solidCalls = 0, solidPass = 0;

for (let s = 0; s < Number(countText); s++) {
	const n = 72 + Math.floor(rand() * 120), shape = Math.floor(rand() * 3), span = 3 + rand() * 6;
	const at = f => {
		const u = f / (n - 1);
		if (shape === 0) return [span * u - span / 2, 0];
		if (shape === 1) { const a = Math.PI * u; return [span / 2 * Math.sin(a), span / 2 - span / 2 * Math.cos(a)]; }
		return [span / 2 * Math.sin(2 * Math.PI * u), (u - 0.5) * 2];
	};
	// round primitives beside the path, on either side, as a set would stand them
	const records = Array.from({ length: 2 + Math.floor(rand() * 4) }, (_, k) => {
		const [x, z] = at(Math.floor(rand() * n)), side = rand() < 0.5 ? -1 : 1, size = 0.6 + rand() * 2.4;
		return { id: `prop-${s}-${k}`, renderer: ["sphere", "cylinder", "cone", "capsule"][Math.floor(rand() * 4)], x: x + (rand() - 0.5) * 2, z: z + side * (1 + rand() * 3), y: 0, rot: rand() * 360, footprint: { width: size, depth: size * (0.6 + rand() * 0.8) }, height: size * (0.8 + rand()) };
	});
	const boxes = Object.fromEntries(records.map(r => {
		const a = r.rot * DEG, c = Math.cos(a), sn = Math.sin(a);
		return [r.id, { pos: [r.x, r.y, r.z], R: [[c, 0, sn], [0, 1, 0], [-sn, 0, c]], half: [r.footprint.width / 2, r.height / 2, r.footprint.depth / 2] }];
	}));
	let current = 0;
	const out = { f0: 0, frames: Array.from({ length: n }, (_, f) => ({ s: { P: body(...at(f)) } })), ctx: { objectsAt: f => { current = f; return boxes; } } };
	const key = `widen-${s}`;
	const flat = new Float64Array(out.frames.flatMap(fr => fr.s.P.flat()));
	subjects.push(JSON.stringify({ key, f0: 0, counts: out.frames.map(fr => fr.s.P.length), P: Buffer.from(flat.buffer).toString("base64"), boxSets: [boxes], boxAt: out.frames.map(() => 0), records }));
	const real = solidsOf(records), ids = Object.keys(real);
	const frames = Array.from({ length: n }, (_, f) => f), ref = { $out: key }, framesRef = { $frames: [0, n - 1] };
	const aims = Object.fromEntries(frames.map(f => { const [x, z] = at(f); return [f, { x, y: 1.3, z }]; }));
	for (const [size, view, side, level, focalMm] of [["wide shot", "profile", "left", "eye", 35], ["medium shot", "front three-quarter", "right", "hip", 50], ["medium-wide shot", "profile", "right", "low", 28]]) {
		const fov = focalMmToFov(focalMm, undefined, aspect);
		const opts = { tanV: Math.tan(fov / 2), aspect, fraction: FRAMING_FRACTIONS[size], levelShare: FRAMING_LEVELS[level], turnDeg: (side === "right" ? -1 : 1) * FRAMING_ANGLES[view], fps: FPS, limit: 240, maxHeight: 60 };
		const log = [];
		const solids = Object.fromEntries(Object.entries(real).map(([id, solid]) => [id, { hits: (box, eye, p) => { solidCalls++; const hit = solid.hits(box, eye, p); if (!hit) solidPass++; log.push([id, current, eye, p, hit]); return hit; } }]));
		let plan;
		try { plan = { value: plain(travel.planTravel(out, frames, { ...opts, solids, aimAt: f => aims[f] })) }; } catch (e) { plan = { error: String(e?.message ?? e) }; }
		calls.push(JSON.stringify({ doc: key, fn: "planTravel", args: plain([ref, framesRef, { ...opts, aims, solids: { $solids: ids, hits: log.splice(0) } }]), out: plan }));
		if (!plan.value?.travels) continue;
		const shot = { id: "shot-travel", startFrame: 0, endFrame: n - 1, subjectIds: ["a"], cameraKeys: [], camera: { mode: "rail", cameraRail: plan.value.points, focalMm, aim: { ids: ["a"] }, dollyTiming: plan.value.dollyTiming, railFollow: defaultRailRange(n), craneHeight: { points: typeof plan.value.height === "number" ? [{ t: 0, height: plan.value.height }, { t: 1, height: plan.value.height }] : plan.value.height } } };
		const table = {};
		const aimAt = (id, f) => { const v = id === "a" ? aims[Math.max(0, Math.min(n - 1, f))] : undefined; table[`${id}|${f}`] = v ?? null; return v; };
		let track;
		try { track = { value: plain(travel.travelTrack({ shot, frameCount: n, fps: FPS, aimAt, filmback: { aspectRatio: aspect }, fovDeg: fov / DEG })) }; } catch (e) { track = { error: String(e?.message ?? e) }; }
		calls.push(JSON.stringify({ doc: key, fn: "travelTrack", args: plain([{ shot, frameCount: n, fps: FPS, aimAt: table, filmback: { aspectRatio: aspect }, fovDeg: fov / DEG }]), out: track }));
		if (!track.value) continue;
		const line = calls.length - 1;
		let checks;
		try { checks = { value: plain(travel.travelChecks(out, track.value, { aspect, solids })) }; } catch (e) { checks = { error: String(e?.message ?? e) }; }
		calls.push(JSON.stringify({ doc: key, fn: "travelChecks", args: plain([ref, { $line: line }, { aspect, solids: { $solids: ids, hits: log.splice(0) } }]), out: checks }));
	}
}
mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, "subjects.jsonl"), subjects.join("\n") + "\n");
writeFileSync(join(outDir, "calls.jsonl"), calls.join("\n") + "\n");
const by = {};
for (const l of calls) { const { fn, out } = JSON.parse(l); by[fn] = (by[fn] ?? 0) + 1; }
const count = { scenes: subjects.length, calls: calls.length, by, solidCalls, solidPass };
writeFileSync(join(outDir, "count.json"), JSON.stringify(count, null, 1));
console.log(JSON.stringify(count));
