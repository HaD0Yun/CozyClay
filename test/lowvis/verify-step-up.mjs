// Ground that changes height is ground (engine-simple/step-up.js): a walk's plants stand on the top under them up to a
// step high and the hips rise over them; a run's plants, and a top higher than a step, are not stepped onto and the
// travel line tells it; a walk that meets no top is the walk of before; the spec's own shift counts first.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { STEP_MOST } from "../../src/lowvis/engine-simple/step-up.js";
import { LEG_LEN } from "../../src/lowvis/engine-simple/solve.js";
import { INDEX as J, JOINT_COUNT } from "../../src/lowvis/rig17.js";
import { createCompileTool } from "../../src/lowvis/pi/compile-tool.mjs";

const at = (c, f, j) => { const i = (f * JOINT_COUNT + j) * 3; return [c.pos[i], c.pos[i + 1], c.pos[i + 2]]; };
const box = h => ({ id: "box", size: [1.4, h, 1.2], at: [0, h / 2, 1.6] });
const scene = (props, s = 1) => ({ frames: 120, characters: [{ id: "a", at: [0, -0.4], heading: 0, ...(s !== 1 ? { scale: s } : {}) }], props });
const walk = { a: [[0, "idle"], [10, "walk", { to: [0, 1.8] }]] };
const ankles = (clip, f) => [J.LeftFoot, J.RightFoot].map(j => at(clip.characters[0], f, j)[1]);

// --- 1. onto a top up to a step high: both feet end on it, the hips rise by it, the plants are in aux.raised ---
for (const s of [0.8, 1, 1.2]) for (const hL of [0.1, 0.3, 0.45]) {
	const h = hL * LEG_LEN * s, flat = buildClip(walk, scene([], s)), up = buildClip(walk, scene([box(h)], s));
	const F = up.clip.frameCount - 1, a0 = ankles(flat.clip, F), a1 = ankles(up.clip, F);
	for (const k of [0, 1]) assert.ok(Math.abs(a1[k] - a0[k] - h) < 1e-6, `scale ${s}, riser ${hL} leg: an ankle ends ${h.toFixed(3)} m higher (${(a1[k] - a0[k]).toFixed(4)})`);
	const hips = at(up.clip.characters[0], F, J.Hips)[1] - at(flat.clip.characters[0], F, J.Hips)[1];
	assert.ok(Math.abs(hips - h) < 0.005, `scale ${s}, riser ${hL} leg: the hips end ${h.toFixed(3)} m higher (${hips.toFixed(4)})`);
	assert.ok(up.aux.raised.some(e => e.on && e.prop === "box" && Math.abs(e.y - h) < 1e-9 && e.from === 0), "the first plant on the box is in aux.raised");
	// no frame with both ankles rising over 12.5 mm, no ankle faster than 0.15 m a frame times the scale
	for (let f = 1; f <= F; f++) {
		const p = [J.LeftFoot, J.RightFoot].map(j => at(up.clip.characters[0], f, j)), q = [J.LeftFoot, J.RightFoot].map(j => at(up.clip.characters[0], f - 1, j));
		assert.ok(!(p[0][1] - q[0][1] > 0.0125 * s && p[1][1] - q[1][1] > 0.0125 * s), `scale ${s}, riser ${hL}: both ankles rise at f${f}`);
		for (const k of [0, 1]) assert.ok(Math.hypot(...p[k].map((v, n) => v - q[k][n])) < 0.15 * s, `scale ${s}, riser ${hL}: an ankle moves ${Math.hypot(...p[k].map((v, n) => v - q[k][n])).toFixed(3)} m at f${f}`);
	}
}
console.log("ok a walk onto a top up to a step high: the feet end on it, the hips rise by it, no two ankles rise together");

// --- 2. higher than a step, and a run: the motion of before, told ---
{
	const high = (STEP_MOST + 0.05) * LEG_LEN, flat = buildClip(walk, scene([])), hi = buildClip(walk, scene([box(high)]));
	assert.deepEqual(Array.from(hi.clip.characters[0].pos), Array.from(flat.clip.characters[0].pos), "a top higher than a step: the walk of before");
	assert.ok(hi.aux.raised.length && hi.aux.raised.every(e => !e.on && e.why === "high"), "and its plants under the top are told as too high");
	const run = { a: [[0, "idle"], [10, "run", { to: [0, 2.6] }]] }, rf = buildClip(run, scene([])), rb = buildClip(run, scene([box(0.2)]));
	assert.deepEqual(Array.from(rb.clip.characters[0].pos), Array.from(rf.clip.characters[0].pos), "a run over a low top: the run of before");
	assert.ok(rb.aux.raised.every(e => !e.on && e.why === "run"), "its plants under the top are told as a run's");
}
console.log("ok higher than a step, or a run: the motion of before, the plants told");

// --- 3. the spec's own shift counts first: a body shifted up as far as the top stands where it stood before ---
{
	const spec = { a: [[0, "idle"], [10, "walk", { to: [0, 1.8] }], [60, "pose", { shift: [0, 0.3, 0], over: 12 }]] };
	const was = buildClip(spec, scene([])), now = buildClip(spec, scene([box(0.3)])), F = 119;
	assert.ok(Math.abs(ankles(now.clip, F)[0] - ankles(was.clip, F)[0]) < 1e-6, "shifted up 0.3 m onto a 0.3 m top: the feet end where the shift alone put them");
}
console.log("ok the spec's shift counts first");

// --- 4. a walk beside props it never steps on: byte-equal clip ---
{
	const props = [{ id: "wall", size: [3, 2.2, 0.2], at: [2.5, 1.1, 0] }, { id: "table", size: [1.2, 0.75, 0.8], at: [-2, 0.375, 2] }];
	const spec = { a: [[0, "walk", { to: [0, 2] }], [50, "turn", { heading: 180 }], [70, "run", { to: [0, -1] }]] };
	assert.deepEqual(Array.from(buildClip(spec, scene(props)).clip.characters[0].pos), Array.from(buildClip(spec, scene([])).clip.characters[0].pos), "props beside the path: the motion of a scene without them");
}
console.log("ok a walk that meets no top: the motion of before");

// --- 4b. what follows on a top goes on from it; a seat a body goes to, a hollow prop and a roof are no ground ---
{
	const plat = { id: "plat", size: [1.6, 0.3, 4], at: [0, 0.15, 3] }, sc = props => ({ frames: 200, characters: [{ id: "a", at: [0, -0.4], heading: 0 }], props });
	const most = clip => { let m = 0; for (let f = 1; f < clip.frameCount; f++) for (const j of [J.Hips, J.LeftFoot, J.RightFoot]) m = Math.max(m, Math.abs(at(clip.characters[0], f, j)[1] - at(clip.characters[0], f - 1, j)[1])); return m; };
	const onTop = [[0, "idle"], [10, "walk", { to: [0, 1.9] }]];
	for (const next of [[80, "kneel"], [80, "lie", { at: [0, 2.2], head: 0 }], [80, "sit", { height: 0.75 }], [80, "run", { to: [0, 4.5] }]]) {
		const r = buildClip({ a: [...onTop, next] }, sc([plat]));
		assert.ok(most(r.clip) < 0.15, `${next[1]} after a walk onto a 0.3 m top: no one-frame drop (${most(r.clip).toFixed(3)} m)`);
		assert.ok(ankles(r.clip, 199).every(y => y > 0.3), `${next[1]} after a walk onto a 0.3 m top: the feet stay on it`);
		assert.ok(r.aux.raised.every(e => e.on), `${next[1]}: no plant under the top`);
	}
	const stool = { id: "stool", size: [0.4, 0.4, 0.4], at: [0, 0.2, 1.5] }, sit = { a: [[0, "idle"], [10, "walk", { to: [0, 1.15], heading: 180 }], [80, "sit", { on: "stool" }], [130, "stand"]] };
	assert.ok(!buildClip(sit, sc([stool])).aux.raised, "a walk to the stool it sits on does not step onto the stool");
	const bare = buildClip(walk, scene([])).clip.characters[0].pos;
	for (const p of [{ id: "room", size: [6, 3, 6], at: [0, 1.5, 1], hollow: true }, { id: "roof", size: [3, 2.6, 3], at: [0, 1.3, 1.5], parts: [{ name: "roof", at: [0, 1.2, 0], size: [3, 0.2, 3] }, { name: "post", at: [1.4, -0.1, 1.4], size: [0.15, 2.4, 0.15] }] }]) {
		const r = buildClip(walk, scene([p]));
		assert.deepEqual(Array.from(r.clip.characters[0].pos), Array.from(bare), `a walk in ${p.id}: the walk of before`);
		assert.ok(!r.aux.raised, `a walk in ${p.id}: nothing told`);
	}
}
console.log("ok what follows on a top goes on from it; a seat ahead, a hollow prop, a roof: no ground");

// --- 5. the text the writer reads: the travel line counts the plants on a top and tells the ones under one ---
const dir = mkdtempSync(join(tmpdir(), "lowvis-step-up-"));
try {
	const tool = createCompileTool({ name: "step-up", outDir: join(dir, "out"), clipFile: join(dir, "clip.json"), variant: "studio" });
	const sc = { frames: 120, characters: [{ id: "a", at: [0, -0.4], heading: 0 }, { id: "b", at: [2, -0.4], heading: 0 }], props: [box(0.3), { id: "crate", size: [1, 0.7, 1], at: [2, 0.35, 1.6] }] };
	const r = tool.call({ scene: sc, spec: { a: walk.a, b: [[0, "idle"], [10, "walk", { to: [2, 1.8] }]] } });
	assert.equal(r.status, "ok", r.text);
	const lines = r.text.split("\n"), a = lines.find(l => l.startsWith("- a f10-")), b = lines.find(l => l.startsWith("- b f10-"));
	assert.match(a, /, \d+ on a top \(up to 0\.30 m\)/, a);
	assert.match(b, /; the plants at f\d+, f\d+, f\d+, f\d+ stand on the floor, under crate's top 0\.70 m up: 0\.70 m over the plant before, a step goes up 0\.\d\d m at most/, b); // 0.43 m times the body the tool makes of the look
	console.log(`ok the travel lines:\n${a}\n${b}`);
} finally {
	rmSync(dir, { recursive: true, force: true });
}
console.log("PASS verify-step-up");
