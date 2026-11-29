#!/usr/bin/env node
// A walk goes at the speed its distance and frames give (gait.js travel, walk-top.js) and the travel line tells one that
// goes faster than a walk (pi/walk-told.mjs). Scenes and specs are written here.
//  1. a turn of over 100 deg before a walk, or at its end, with too few frames left for the walk: the body turns as it
//     walks, so the hips go at about the speed its distance over all its frames gives, and it ends where and facing as
//     asked; with the frames, the turn on the spot is as before
//  2. two legs of a chain meet at the slower leg's mean speed: the slow leg keeps its own pace
//  3. a walk past the fastest walk of its body is told once, with numbers the clip gives again; given the frames the line
//     names, the same walk is not told; a walk at a walk's pace is not told
//  4. while the body turns as it walks or runs, a planted foot stays within 45 deg of the way the pelvis faces (it turns
//     on its toe, which does not slide), the hips stay about as high as in the same move without a turn, and no joint
//     goes under the floor
//  5. the line's forms: a character's first walk past the bound in full, its next five with their numbers, the rest by
//     their frame; the frames a walk needs only for a walk whose pace is the engine's; no line for a lunge
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { qRotate } from "../../src/lowvis/engine-simple/math.js";
import { WALK_TOP, walkFrames } from "../../src/lowvis/engine-simple/walk-top.js";
import { measure, travel } from "../../src/lowvis/pi/measure.mjs";
import { INDEX as J, JOINT_COUNT } from "../../src/lowvis/rig17.js";

const RE = /the walk at f(\d+) goes faster than a walk: ([\d.]+) m\/s over (?:its fastest second|its \d+ frames), a walk's top ([\d.]+) m\/s; its ([\d.]+) m need (\d+) frames at a walk from a stand to a stand \(it has (\d+)\), or run/;
function run(acts, { frames, heading = 0, scale = 1 }) {
	const spec = { demo: "x", a: [[0, "idle", {}], ...acts] }, { clip, aux } = buildClip(spec, { frames, characters: [{ id: "a", at: [0, 0], heading, ...(scale === 1 ? {} : { scale }) }], props: [] });
	const c = clip.characters[0], hip = f => { const i = (f * JOINT_COUNT + J.Hips) * 3; return [c.pos[i], c.pos[i + 2]]; };
	const v = [0]; for (let f = 1; f < frames; f++) { const a = hip(f - 1), b = hip(f); v.push(Math.hypot(b[0] - a[0], b[1] - a[1]) * 24); }
	const yaw = f => { const l = (f * JOINT_COUNT + J.LeftUpLeg) * 3, r = (f * JOINT_COUNT + J.RightUpLeg) * 3; return Math.atan2(-(c.pos[l + 2] - c.pos[r + 2]), c.pos[l] - c.pos[r]) * 180 / Math.PI; };
	// body: over the frames a..b, the furthest a planted foot points from the way the pelvis faces (deg), the hips' and
	// the lowest joint's least height over the body's scale (m), and the foot slide row (mm)
	const footYaw = (f, j) => { const i = (f * JOINT_COUNT + j) * 4, d = qRotate([c.quat[i], c.quat[i + 1], c.quat[i + 2], c.quat[i + 3]], [0, 0, 1]); return Math.atan2(d[0], d[2]) * 180 / Math.PI; };
	const body = (a, b) => {
		let twist = 0, hips = Infinity, low = Infinity;
		for (let f = a; f <= b; f++) {
			[J.LeftFoot, J.RightFoot].forEach((j, side) => { if (aux.contacts.a[f][side]) twist = Math.max(twist, off(footYaw(f, j), yaw(f))); });
			hips = Math.min(hips, c.pos[(f * JOINT_COUNT + J.Hips) * 3 + 1] / scale);
			for (let j = 0; j < JOINT_COUNT; j++) low = Math.min(low, c.pos[(f * JOINT_COUNT + j) * 3 + 1] / scale);
		}
		return { twist, hips, low, slide: measure(clip, aux).find(r => r.key === "slide").value };
	};
	return { c, hip, v, yaw, body, lines: travel(clip, aux, spec).flatMap(t => t.told) };
}
const off = (a, b) => Math.abs(((a - b + 540) % 360) - 180);

// --- 1 ---
for (const [name, d, N, heading, end, scale] of [["turned away 180, 2.5 m in 40 frames", 2.5, 40, 180, null, 1], ["turned away 135, 4 m in 70 frames, scale 1.2", 4, 70, 135, null, 1.2], ["arrives facing back, 2 m in 36 frames", 2, 36, 0, 180, 1], ["both, 1.5 m in 30 frames, scale 0.8", 1.5, 30, 160, 170, 0.8]]) {
	const L = d * scale, o = { to: [0, L], ...(end != null && { heading: end }) }, r = run([[10, "walk", o], [10 + N, "idle", {}]], { frames: 10 + N + 30, heading, scale });
	const moving = r.v.slice(11, 11 + N).filter(x => x / scale > 0.3), mean = moving.reduce((x, y) => x + y, 0) / moving.length / scale, asked = d / N * 24;
	assert.ok(mean < asked * 1.3, `${name}: the hips go ${mean.toFixed(2)} m/s over the frames they travel, the walk asks ${asked.toFixed(2)}`);
	const p = r.hip(10 + N + 29);
	assert.ok(Math.hypot(p[0], p[1] - L) < 0.03 * scale && off(r.yaw(10 + N + 29), end ?? 0) < 3, `${name}: ends at its place facing ${end ?? 0} (${p.map(x => x.toFixed(2))}, ${r.yaw(10 + N + 29).toFixed(1)})`);
	assert.ok(!r.lines.some(t => /on the spot/.test(t)), `${name}: no turn on the spot`);
	console.log(`ok 1 ${name}: ${mean.toFixed(2)} m/s over the frames it travels, asked ${asked.toFixed(2)}`);
}
{
	const N = walkFrames(2) + 30, r = run([[10, "walk", { to: [0, 2] }], [10 + N, "idle", {}]], { frames: 10 + N + 30, heading: 180 }), still = r.v.slice(11, 25).every(x => x < 0.3);
	assert.ok(still, "with the frames for the walk after it, the turn on the spot comes first, the hips still");
	console.log("ok 1 with the frames: the turn on the spot comes first");
}

// --- 2 ---
{
	const r = run([[10, "walk", { to: [0, 2] }], [90, "walk", { to: [0, 3.2] }], [110, "idle", {}]], { frames: 150 }), slow = 2 / 80 * 24;
	const ahead = f => (r.hip(f + 6)[1] - r.hip(f - 7)[1]) / 13 * 24; // along its way, so the hips' sway does not count
	const top = Math.max(...Array.from({ length: 50 }, (_, k) => ahead(35 + k))); // its last 13-frame window ends at f90
	assert.ok(top < slow * 1.2, `a slow leg before a fast one keeps its pace: 13-frame peak ${top.toFixed(2)} m/s, its mean ${slow.toFixed(2)} (at the branch point 0.85 at f84)`);
	console.log(`ok 2 a slow leg before a fast one: peak ${top.toFixed(2)} m/s, mean ${slow.toFixed(2)}`);
}

// --- 3 ---
for (const [name, d, N, heading, scale] of [["3 m in 30 frames", 3, 30, 0, 1], ["1.2 m in 10 frames, scale 0.8", 1.2, 10, 0, 0.8], ["5 m in 60 frames, turned away", 5, 60, 170, 1.2]]) {
	const L = d * scale, mk = n => run([[10, "walk", { to: [0, L] }], [10 + n, "idle", {}]], { frames: 10 + n + 30, heading, scale }), r = mk(N), told = r.lines.filter(t => RE.test(t));
	assert.equal(told.length, 1, `${name}: told once: ${r.lines.join("; ")}`);
	const [, f, most, top, dist, need, has] = RE.exec(told[0]).map(Number), step = r.v.slice(11, 11 + N).map(x => x / 24), w = Math.min(24, N);
	let m = 0; for (let k = 0; k + w <= N; k++) m = Math.max(m, step.slice(k, k + w).reduce((x, y) => x + y, 0) / w * 24);
	assert.ok(f === 10 && has === N && Math.abs(most - m) < 0.006 && Math.abs(top - WALK_TOP * scale) < 0.006 && Math.abs(dist - step.reduce((x, y) => x + y, 0)) < 0.006, `${name}: the numbers are the clip's: ${told[0]}`);
	assert.equal(need, walkFrames(dist / scale), `${name}: the frames named are walkFrames of its ground`);
	const again = mk(need).lines.filter(t => RE.test(t));
	assert.equal(again.length, 0, `${name}: given ${need} frames, not told: ${again.join("; ")}`);
	console.log(`ok 3 ${name}: ${told[0].length} characters; with ${need} frames it is not told`);
}
assert.ok(!run([[10, "walk", { to: [0, 3] }], [70, "idle", {}]], { frames: 100 }).lines.some(t => RE.test(t)), "a walk at 1.2 m/s is not told");
console.log("ok 3 a walk at a walk's pace is not told");

// --- 4 ---
for (const [name, verb, d, N, heading, end, scale] of [["a walk turned away 180, 2.5 m in 40 frames", "walk", 2.5, 40, 180, null, 1], ["a walk that arrives facing back, 1.7 m in 34 frames", "walk", 1.7, 34, 0, 180, 1], ["a walk that arrives facing back, 2.6 m in 45 frames, scale 1.2", "walk", 2.6, 45, 0, 180, 1.2],
	["a walk turned away 150, arriving 140 off, 3.1 m in 60 frames, scale 0.8", "walk", 3.1, 60, 150, -140, 0.8], ["a run that arrives 130 off, 1.5 m in 9 frames", "run", 1.5, 9, 0, 130, 1], ["a run turned away 180 that arrives facing back, 4 m in 17 frames", "run", 4, 17, 180, 180, 1]]) {
	const L = d * scale, mk = (h, e) => run([[10, verb, { to: [0, L], ...(e != null && { heading: e }) }], [10 + N, "idle", {}]], { frames: 10 + N + 30, heading: h, scale }).body(10, 10 + N);
	const turn = mk(heading, end), plain = mk(0, null);
	assert.ok(turn.twist < 52, `${name}: a planted foot points ${turn.twist.toFixed(0)} deg from the pelvis (45 and the pelvis' own sway at most)`);
	assert.ok(turn.hips > plain.hips - 0.1, `${name}: the hips come down to ${turn.hips.toFixed(2)} m, without a turn to ${plain.hips.toFixed(2)}`);
	assert.ok(turn.low > 0.05 && turn.slide < 5, `${name}: the lowest joint is ${turn.low.toFixed(3)} m over the floor, a planted foot slides ${turn.slide.toFixed(1)} mm`);
	console.log(`ok 4 ${name}: foot ${turn.twist.toFixed(0)} deg from the pelvis, hips down to ${turn.hips.toFixed(2)} (${plain.hips.toFixed(2)} without a turn), slide ${turn.slide.toFixed(1)} mm`);
}

// --- 5 ---
{
	const acts = [], N = 12; // eight walks of 2 m in 12 frames each, a stand between them
	for (let k = 0; k < 8; k++) acts.push([10 + k * 20, "walk", { to: [0, k % 2 ? 0 : 2] }], [10 + k * 20 + N, "idle", {}]);
	const lines = run(acts, { frames: 10 + 8 * 20 + 10 }).lines;
	assert.equal(lines.length, 8, `eight walks past the bound, eight told: ${lines.join(" | ")}`);
	assert.ok(RE.test(lines[0]) && lines[0].includes(`over its ${N} frames`), `the first in full, over its own frames when under a second: ${lines[0]}`);
	for (const t of lines.slice(1, 6)) assert.match(t, /^also the walk at f\d+: [\d.]+ m\/s over its 12 frames, its [\d.]+ m need \d+ frames \(it has 12\)$/);
	assert.match(lines[6], /^also the walk at f130 \(numbers: for a character's first 6\)$/);
	assert.equal(lines[7], "also the walk at f150");
	console.log(`ok 5 eight fast walks: ${lines[0].length} characters, then ${lines[1].length} each, then ${lines[6].length} and ${lines[7].length}`);
	const counted = run([[10, "walk", { to: [0, 2.8], steps: 4 }], [20, "idle", {}]], { frames: 60 }).lines.filter(t => /faster than a walk/.test(t));
	assert.ok(counted.length === 1 && !/need \d+ frames/.test(counted[0]), `a counted walk past the bound is told without the frames a plain walk needs: ${counted}`);
	const lunge = run([[10, "walk", { to: [0, 0.8], steps: 1 }], [18, "idle", {}]], { frames: 60 }).lines.filter(t => /faster than a walk/.test(t));
	assert.equal(lunge.length, 0, `a lunge is not told as a walk: ${lunge}`);
	console.log("ok 5 a counted walk without the frames clause, a lunge not told");
}
