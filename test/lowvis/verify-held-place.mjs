// A place lets a held prop go on its target however its hands hold it (engine-simple/place.js), and says why when a
// hand could not get it there; a one-hand prop tipped since the take and the reach assist's hinge are rows of their own
// (pi/held-rows.mjs); the release note says what a plain release does. Scenes written here: a table, one prop.
import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildClip, NOTES } from "../../src/lowvis/engine-simple/engine.js";
import { createCompileTool } from "../../src/lowvis/pi/compile-tool.mjs";

const table = { id: "table", size: [1, 0.75, 0.6], at: [0, 0.375, 0.75] };
const scene = (prop, { scale = 1, frames = 72, at = [0, 0.1] } = {}) => ({ frames, characters: [{ id: "a", at, heading: 0, ...(scale === 1 ? {} : { scale }) }], props: [table, { moves: true, ...prop }] });
const box = { id: "p", size: [0.4, 0.3, 0.3], at: [0, 0.9, 0.75] }, mug = { id: "p", size: [0.08, 0.1, 0.08], at: [-0.2, 0.8, 0.55] };
const T = [0.25, 0.92, 0.7];
const sides = { L: [0.23, 0, 0], R: [-0.23, 0, 0] };
const CASES = [
	["both hands at the side centres", box, { a: [[6, "hold", { prop: "p", hand: "both", at: sides, over: 12 }], [24, "place", { prop: "p", at: T, over: 16 }]] }],
	["both hands off the centre", box, { a: [[6, "hold", { prop: "p", hand: "both", at: { L: [0.23, 0.15, -0.15], R: [-0.23, 0.15, -0.15] }, over: 12 }], [24, "pose", { hands: [0.2, 0.3, 0.35], over: 12 }], [40, "place", { prop: "p", at: T, over: 16 }]] }],
	["the right hand alone, no at", mug, { a: [[4, "pose", { R: { on: "p" }, over: 10 }], [16, "hold", { prop: "p", hand: "R" }], [24, "pose", { R: [-0.2, 0.35, 0.3], over: 12 }], [40, "place", { prop: "p", at: [0.05, 0.85, 0.5], over: 14 }]] }],
	["the left hand alone, at a side", box, { a: [[6, "hold", { prop: "p", hand: "L", at: [0.23, 0, 0], over: 12 }], [24, "pose", { L: [0.25, 0.3, 0.3], over: 12 }], [40, "place", { prop: "p", at: [-0.1, 0.95, 0.6], over: 14 }]] }],
	["a carry with the hands on its sides", box, { a: [[4, "pose", { L: { on: "p", at: [0.23, 0, 0] }, R: { on: "p", at: [-0.23, 0, 0] }, over: 12 }], [18, "carry", { prop: "p" }], [22, "pose", { hands: [0.23, 0.35, 0.4], over: 12 }], [40, "place", { prop: "p", at: T, over: 16 }]] }],
	["both hands, a body of scale 1.3", box, { a: [[6, "hold", { prop: "p", hand: "both", at: sides, over: 12 }], [24, "place", { prop: "p", at: [0.3, 0.9, 0.7], over: 16 }]] }, { scale: 1.3 }],
];
const dir = mkdtempSync(join(tmpdir(), "held-place-"));
let k = 0;
const tool = () => createCompileTool({ name: `held-place-${k++}`, outDir: join(dir, `o${k}`), clipFile: join(dir, `c${k}.json`), variant: "studio", figure: "cube" });
for (const [name, prop, spec, opt] of CASES) {
	const { aux } = buildClip(structuredClone({ ...spec, demo: "x" }), scene(prop, opt));
	assert.equal(aux.placed.length, 1, `${name}: one place`);
	assert.ok(aux.placed[0].held && aux.placed[0].miss < 0.01, `${name}: let go within 10 mm of its target, ${(aux.placed[0].miss * 1000).toFixed(1)} mm`);
	const r = tool().call({ scene: scene(prop, opt), spec });
	assert.equal(r.status, "ok", r.text);
	const row = r.rows.find(x => x.key === "place:p");
	assert.ok(row && row.tol === 10 && row.value < 10, `${name}: the place row is within its tolerance`);
	assert.ok(!r.text.includes("- place: p"), `${name}: a place on its target is not told`);
}
console.log(`ok ${CASES.length} ways of holding: let go within 10 mm of the place's at, not told`);

// out of reach: the row tells by how much each holding hand ended off where the place sent it, and why
{
	const spec = { a: [[6, "hold", { prop: "p", hand: "both", at: sides, over: 12 }], [24, "place", { prop: "p", at: [1.2, 0.9, 1.4], over: 16 }]] };
	const r = tool().call({ scene: scene(box), spec }), line = r.text.split("\n").find(l => l.startsWith("- place: p let go this far from its target"));
	assert.match(line, /a's L hand ended \d+ mm off where the place sends it, which is \d+ mm beyond the arm's reach from the shoulder/, line);
	assert.match(line, /a's R hand ended \d+ mm off where the place sends it/, line);
	console.log("ok a place out of reach says how far each hand ended off and how far beyond the reach");
}

// one hand on a side of the box, a place low and far (the body bends for it, so the hand turns on its way): the point
// the hand is sent to settles, so the hand slows into it and the box is let go near its at
{
	const spec = { a: [[0, "idle"], [6, "hold", { prop: "p", hand: "R", at: [-0.23, 0, 0], over: 12 }], [22, "pose", { R: [-0.25, 0.3, 0.3], over: 12 }], [44, "place", { prop: "p", at: [0.2, 0.45, 0.45], over: 16 }]] };
	const { clip, aux } = buildClip(structuredClone({ ...spec, demo: "x" }), scene({ ...box, at: [-0.2, 0.9, 0.6] }, { frames: 96 }));
	const p = clip.props.find(x => x.id === "p"), step = f => Math.hypot(...[0, 1, 2].map(k => p.pos[f * 3 + k] - p.pos[(f - 1) * 3 + k]));
	assert.ok(step(59) < step(58) && step(58) < step(57) && step(59) < 0.06, `the box slows into the place: ${[57, 58, 59].map(f => (step(f) * 1000).toFixed(0)).join(", ")} mm a frame`);
	assert.ok(aux.placed[0].miss < 0.03, `and is let go ${(aux.placed[0].miss * 1000).toFixed(1)} mm off its at`);
	console.log(`ok one hand on its side, a low far place: the box's last steps ${[57, 58, 59].map(f => (step(f) * 1000).toFixed(0)).join(", ")} mm, let go ${(aux.placed[0].miss * 1000).toFixed(1)} mm off`);
}

// a one-hand prop tipped with the forearm is told; the same with aim is not (the turn was asked)
{
	const long = { id: "p", size: [0.05, 0.05, 1.2], at: [-0.2, 0.775, 0.6] };
	const moves = [[6, "hold", { prop: "p", hand: "R", at: [0, 0, -0.55], over: 12 }], [28, "pose", { R: [-0.25, 0.6, 0.2], over: 8 }], [40, "pose", { R: [-0.2, 0.0, 0.4], over: 6 }]];
	const plain = tool().call({ scene: scene(long), spec: { a: moves } }), aimed = tool().call({ scene: scene(long), spec: { a: [...moves, [20, "pose", { aim: { z: [0, 1, 0.3] }, over: 6 }]] } });
	const row = plain.rows.find(x => x.key === "heldTurn:a");
	assert.ok(row && row.value > 30 && row.prop === "p", "the tip from the take is a row");
	assert.match(plain.text, /- p in one hand tipped from how it lay at the take: \d+\.\d deg @f\d+ a \(in a's R hand alone since f18, fixed in it as it lay then, and the hand turns with the forearm; tipped over 30 deg on \d+ frames, f\d+-\d+ \(a turn about the vertical not counted\)\)/);
	assert.ok(!aimed.rows.some(x => x.key === "heldTurn:a"), "with aim the turn was asked: no row");
	console.log(`ok a one-hand prop tipped ${row.value.toFixed(0)} deg is told, not with aim`);
}

// the reach assist's hinge past 45 degrees is a row with its frames and the hips' drop
{
	const far = { id: "p", size: [0.3, 0.2, 0.3], at: [0, 0.85, 0.75] };
	const r = tool().call({ scene: scene(far, { at: [0, -0.15] }), spec: { a: [[6, "hold", { prop: "p", hand: "both", at: { L: [0.18, 0, 0], R: [-0.18, 0, 0] }, over: 14 }], [26, "pose", { hands: [0.18, 0.25, 0.35], over: 14 }]] } });
	assert.match(r.text, /- hips hinged by the reach assist: \d+\.\d deg @f\d+ a \(toward a hand target past 0\.95 of the arm's reach; hips lowered up to \d+ mm; over 45 deg on \d+ frames, f\d+-\d+\)/);
	const near = tool().call({ scene: scene(far, { at: [0, 0.42] }), spec: { a: [[6, "hold", { prop: "p", hand: "both", at: { L: [0.18, 0, 0], R: [-0.18, 0, 0] }, over: 14 }]] } });
	assert.ok(!near.rows.some(x => x.key.startsWith("assist:")), "standing close: no assist row");
	console.log("ok the reach assist's hinge is told past 45 deg, not when the body stands close");
}

// the release note is true: a plain release leaves the prop where it is, in the air too
{
	assert.ok(NOTES.includes("a released prop stays where it is let go, in the air too; one released with roll: true keeps the hand's velocity exactly, so a swing that is not straight sends it off line"));
	const ball = { id: "p", size: [0.1, 0.1, 0.1], at: [-0.25, 0.9, 0.35], shape: "sphere" };
	const spec = roll => ({ a: [[4, "hold", { prop: "p", hand: "R", over: 0 }], [10, "pose", { R: [-0.25, 0.1, -0.3], over: 10 }], [22, "pose", { R: [-0.25, 0.5, 0.5], over: 10 }], [28, "release", { prop: "p", ...(roll ? { roll: true } : {}) }]] });
	const at = (clip, f) => clip.props.find(p => p.id === "p").pos.slice(f * 3, f * 3 + 3);
	const still = buildClip(structuredClone({ ...spec(false), demo: "x" }), scene(ball)).clip, rolled = buildClip(structuredClone({ ...spec(true), demo: "x" }), scene(ball)).clip;
	assert.deepEqual(Array.from(at(still, 40)), Array.from(at(still, 29)), "a plain release: where it was let go");
	assert.ok(at(still, 29)[1] > 0.3, "in the air");
	assert.ok(Math.hypot(...[0, 1, 2].map(n => at(rolled, 30)[n] - at(rolled, 29)[n])) * 24 > 0.5, "with roll it moves on");
	console.log("ok the release note: a plain release stays, in the air too; roll moves on");
}
console.log("PASS verify-held-place");
