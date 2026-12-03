// A hand target on a thing is the palm's place (engine-simple/touch.js, hand-touch.js): the palm lies on the surface and
// faces it, across a thin long thing; `with` names another point of the hand (the back, the edge) or the wrist itself,
// which keeps the wrist on the point as before; a target on nothing keeps the wrist on it. Where the wrist's range stops
// the turn, what is left is told: the clip's `touches` and a `palm:` row with the same angle.
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { pointOf } from "../../src/lowvis/engine-simple/touch.js";
import { INDEX as J } from "../../src/lowvis/rig17.js";
import { qConj, qMul, qRotate } from "../../src/lowvis/engine-simple/math.js";
import { pastRange } from "../../src/lowvis/engine-simple/arm-turn.js";
import { measure } from "../../src/lowvis/pi/measure.mjs";

const HAND = [J.LeftHand, J.RightHand], FORE = [J.LeftForeArm, J.RightForeArm], F = 70;
const def = props => ({ frames: 100, characters: [{ id: "a", at: [0, 0], heading: 0 }], props });
const built = (props, hands) => buildClip({ demo: "t", a: [[0, "idle"], [12, "pose", { ...hands, over: 16 }], [80, "pose", { L: "rest", R: "rest", over: 12 }]] }, def(props));
const at = (clip, f, j) => { const c = clip.characters[0]; return { p: [...c.pos.slice((f * 17 + j) * 3, (f * 17 + j) * 3 + 3)], q: [...c.quat.slice((f * 17 + j) * 4, (f * 17 + j) * 4 + 4)] }; };
const add = (a, b) => a.map((v, k) => v + b[k]), sub = (a, b) => a.map((v, k) => v - b[k]), len = a => Math.hypot(...a), dot = (a, b) => a.reduce((s, v, k) => s + v * b[k], 0);
/** The point `kind` of hand i on frame f and the way its face looks (world). */
const point = (clip, f, i, kind) => { const w = at(clip, f, HAND[i]), P = pointOf(HAND[i], kind); return { p: add(w.p, qRotate(w.q, P.off)), face: qRotate(w.q, P.F), wrist: w.p }; };
const mm = v => (v * 1000).toFixed(1), deg = v => ((Math.acos(Math.max(-1, Math.min(1, v))) * 180) / Math.PI).toFixed(1);

// a bar 0.04 m thick overhead: each palm on its surface, facing its axis
const bar = { id: "bar", size: [1.2, 0.04, 0.04], at: [0, 1.8, 0.25] }, onBar = (x, more = {}) => ({ on: "bar", at: [x, 0, 0], ...more });
const hang = built([bar], { L: onBar(0.24), R: onBar(-0.24) });
for (const i of [0, 1]) {
	const { p, face, wrist } = point(hang.clip, F, i, "palm"), axis = [p[0], 1.8, 0.25], gap = len(sub(p, axis)) - 0.02, inward = sub(axis, p).map(v => v / len(sub(axis, p)));
	assert.ok(Math.abs(gap) < 0.002, `bar: palm ${i} on the surface (${mm(gap)} mm)`);
	assert.ok(dot(face, inward) > Math.cos((10 * Math.PI) / 180), `bar: palm ${i} faces the bar (${deg(dot(face, inward))} deg)`);
	assert.ok(len(sub(wrist, axis)) > 0.04, `bar: the wrist is not on the bar (${mm(len(sub(wrist, axis)))} mm from its axis)`);
}
assert.deepEqual(hang.clip.characters[0].touches.map(t => [t.hand, t.on, t.with]), [[0, "bar", "palm"], [1, "bar", "palm"]], "the clip names each touch");
console.log("ok bar: both palms on the surface, facing it");

// with: "wrist" keeps the wrist on the point and no touch is recorded; with: "back" puts the back of the hand there
const wrist = built([bar], { L: onBar(0.24, { with: "wrist" }), R: onBar(-0.24, { with: "wrist" }) });
assert.equal(wrist.clip.characters[0].touches, undefined, "with wrist: no touch");
assert.ok(len(sub(at(wrist.clip, F, J.LeftHand).p, [0.24, 1.8, 0.25])) < 0.002, "with wrist: the wrist on the bar's point");
const table = { id: "table", size: [1.2, 0.05, 0.7], at: [0, 0.85, 0.55] };
const back = built([table], { L: { on: "table", at: [0.2, 0.025, -0.2], with: "back" } }), bk = point(back.clip, F, 0, "back");
assert.ok(Math.abs(bk.p[1] - 0.875) < 0.002 && bk.face[1] < -0.9, `with back: the back of the hand on the table, facing down (${mm(bk.p[1] - 0.875)} mm, ${deg(-bk.face[1])} deg)`);
console.log("ok words: with wrist keeps the wrist on the point; with back lays the back of the hand on the table");

// a target on nothing: the wrist on the point, no touch
const air = built([], { L: [0.25, 0.1, 0.4] });
assert.equal(air.clip.characters[0].touches, undefined, "a point in the air: no touch");
console.log("ok air: a target on nothing keeps the wrist on it");

// a wall pushed at chest height: the palm on it; what the wrist's range leaves is told, bounded and the same in both
const wall = built([{ id: "wall", size: [3, 2.2, 0.2], at: [0, 1.1, 0.75] }], { L: { on: "wall", at: [0.25, 0.3, -0.1] }, R: { on: "wall", at: [-0.25, 0.3, -0.1] } });
const left = wall.clip.characters[0].touches, rows = measure(wall.clip, wall.aux).filter(r => r.key.startsWith("palm:"));
for (const i of [0, 1]) assert.ok(Math.abs(point(wall.clip, F, i, "palm").p[2] - 0.65) < 0.002, `wall: palm ${i} on its face`);
assert.ok(left.every(t => t.off > 20 && t.off <= 90), `wall: the angle left is told (${left.map(t => t.off)})`);
assert.deepEqual(rows.map(r => Math.round(r.value)).sort(), left.map(t => t.off).sort(), "wall: the palm rows tell the clip's angles");
console.log(`ok wall: palms on the wall, ${left.map(t => t.off).join(" and ")} deg left past the wrist's range and told`);
// the turn that is left stays within the wrist's range on every held frame
for (const i of [0, 1]) for (let f = 30; f < 78; f++) { const past = pastRange(qMul(qConj(at(wall.clip, f, FORE[i]).q), at(wall.clip, f, HAND[i]).q), HAND[i]).past; assert.ok(past < 0.5, `wall: hand ${i} within the wrist's range on f${f} (${past.toFixed(1)} deg past)`); }

// a place written on a face is met where it lies (within 0.05 m), not on another face that suits the wrist better
const cart = built([{ id: "cart", size: [0.6, 0.9, 0.8], at: [0, 0.45, 0.85] }], { L: { on: "cart", at: [0.2, 0.3, -0.4] }, R: { on: "cart", at: [-0.2, 0.3, -0.4] } });
for (const i of [0, 1]) { const off = len(sub(point(cart.clip, F, i, "palm").p, [i ? -0.2 : 0.2, 0.75, 0.45])); assert.ok(off < 0.05, `cart: palm ${i} on the back face where its place is written (${mm(off)} mm off)`); }
const ball = built([{ id: "ball", shape: "sphere", size: [0.6, 0.6, 0.6], at: [0, 1.0, 0.55] }], { L: { on: "ball", at: [0.3, 0, 0] }, R: { on: "ball", at: [-0.3, 0, 0] } });
for (const i of [0, 1]) { const off = len(sub(point(ball.clip, F, i, "palm").p, [i ? -0.3 : 0.3, 1.0, 0.55])); assert.ok(off < 0.06, `ball: palm ${i} on the side its place is written on (${mm(off)} mm off)`); }
console.log("ok place: a place written on a face or on a ball's side is met there");

// a word the engine does not have is refused by name
assert.throws(() => built([table], { L: { on: "table", at: [0.2, 0.025, -0.2], with: "fist" } }), /pose at frame 12: with wants "palm", "back", "edge", "wrist", got "fist"/);
assert.throws(() => built([table], { L: { on: "table", at: [0.2, 0.025, -0.2], fingers: "up" } }), /fingers wants \[x, y, z\]/);
assert.throws(() => buildClip({ demo: "t", a: [[0, "hold", { prop: "table", hand: "L", with: "fist" }]] }, def([table])), /hold at frame 0: with wants/);
console.log("ok refused: with and fingers that are no word of the engine");

// after a place the next key starts from where the wrist is: no step of the palm's offset on its first frame
{
	const box = { id: "box", size: [0.4, 0.3, 0.3], at: [0, 1.0, 0.45] }, bench = { id: "bench", size: [0.8, 0.85, 0.4], at: [0, 0.425, 0.45] };
	const b = buildClip({ demo: "t", a: [[0, "idle"], [10, "hold", { prop: "box", hand: "both", at: { L: [0.2, 0, 0], R: [-0.2, 0, 0] }, over: 14 }], [30, "pose", { L: [0.2, 0.3, 0.35], R: [-0.2, 0.3, 0.35], over: 14 }], [60, "place", { prop: "box", at: [0, 1.0, 0.45], over: 20 }], [86, "pose", { L: "rest", R: "rest", over: 12 }]] }, { frames: 110, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [box, bench] });
	const step = Math.max(...[0, 1].map(i => len(sub(at(b.clip, 86, HAND[i]).p, at(b.clip, 85, HAND[i]).p))));
	assert.ok(step < 0.01, `after the place the wrist goes on from where it is (${mm(step)} mm on the next key's first frame)`);
	console.log(`ok after a place: ${mm(step)} mm on the next key's first frame`);
}
