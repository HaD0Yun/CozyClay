// The hands that hold: the engine keeps them in the clip (clip.js holds), the Studio's track curls those hands' fingers
// (studio/take.js) and the skin draws a hand closed where its fingers are curled (studio/skin-pose.js); a holding hand's
// palm turns toward the face it holds (engine-simple/hand-hold.js) without moving the wrist, the prop or any other joint.
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { serializeClip, validateClip } from "../../src/lowvis/clip.js";
import * as THREE from "three";
import { INDEX as J, JOINT_COUNT as NJ, qConj, qMul, qRotate } from "../../src/lowvis/rig17.js";
import { wristAngles } from "../../src/lowvis/engine-simple/arm-turn.js";
import { clipTrack } from "../../src/kernel/lowvis-kernel.js";
import { fingerBones, followBones } from "../../src/lowvis/studio/skin-pose.js";

const table = { id: "table", size: [1.2, 0.75, 0.6], at: [0, 0.375, 0.75] };
const scene = (props, frames = 72, characters = [{ id: "a", at: [0, 0.15], heading: 0 }]) => ({ frames, characters, props: [table, ...props] });
const box = { id: "box", size: [0.3, 0.2, 0.3], at: [-0.15, 0.85, 0.6], moves: true };
const build = (def, spec) => buildClip(structuredClone({ demo: "hand", ...spec }), structuredClone(def)).clip;

// 1. holds: which hands, on which frames; a clip that holds nothing has none
{
	const one = build(scene([box]), { a: [[0, "idle"], [6, "hold", { prop: "box", hand: "R", at: [-0.17, 0, 0], over: 10 }], [30, "pose", { R: [-0.2, 0.3, 0.3], over: 12 }], [50, "release", { prop: "box" }]] });
	const h = one.characters[0].holds;
	assert.equal(h.length, 72);
	const held = [...h.keys()].filter(f => h[f]);
	assert.ok(held.length > 20 && held.every(f => h[f] === 2), "the right hand alone holds");
	assert.ok(h[49] === 2 && h[50] === 0 && h[0] === 0, "from the take to the let-go");
	const both = build(scene([box]), { a: [[0, "idle"], [6, "hold", { prop: "box", hand: "both", over: 10 }]] }).characters[0].holds;
	assert.ok(both.includes(3) && !both.includes(1) && !both.includes(2), "both hands");
	const carry = build(scene([box]), { a: [[0, "idle"], [6, "carry", { prop: "box", over: 10 }]] }).characters[0].holds;
	assert.ok(carry.includes(3), "a carry holds with both hands");
	const none = build(scene([box]), { a: [[0, "idle"], [10, "pose", { R: { prop: "box" }, over: 12 }]] });
	assert.equal(none.characters[0].holds, undefined, "no holds when nothing is held");
	assert.ok(!serializeClip(none).includes("holds"));
	const parsed = JSON.parse(serializeClip(one));
	assert.deepEqual(parsed.characters[0].holds, Array.from(h));
	assert.ok(validateClip(parsed).ok);
	parsed.characters[0].holds[3] = 5;
	assert.ok(!validateClip(parsed).ok, "a holds value past 3 is refused");
}

// 2. the palm faces the held face; the wrist stays on its place
{
	const clip = build(scene([box]), { a: [[0, "idle"], [6, "hold", { prop: "box", hand: "R", at: [-0.17, 0, 0], over: 10 }]] });
	const c = clip.characters[0], p = clip.props.find(x => x.id === "box"), f = 40, j = J.RightHand;
	const q = Array.from(c.quat.slice((f * NJ + j) * 4, (f * NJ + j) * 4 + 4)), w = Array.from(c.pos.slice((f * NJ + j) * 3, (f * NJ + j) * 3 + 3));
	const pq = Array.from(p.quat.slice(f * 4, f * 4 + 4)), local = qRotate(qConj(pq), w.map((v, k) => v - p.pos[f * 3 + k]));
	assert.ok(local[0] < -0.15, "the wrist is off the box's -x face");
	const palm = qRotate(q, [0, -1, 0]), inward = qRotate(pq, [1, 0, 0]);
	const angle = Math.acos(Math.min(1, palm.reduce((s, v, k) => s + v * inward[k], 0))) * 180 / Math.PI;
	assert.ok(angle < 45, `palm toward the held face: ${angle.toFixed(1)} deg`);
	// the turn is divided: the hand joint against the forearm within a wrist's range (bend 40, sideways 20 deg) on every
	// held frame, and the turn comes with the reach (no frame step past RATE's 10 deg at the take)
	const D = g => qMul(qConj(Array.from(c.quat.slice((g * NJ + J.RightForeArm) * 4, (g * NJ + J.RightForeArm) * 4 + 4))), Array.from(c.quat.slice((g * NJ + j) * 4, (g * NJ + j) * 4 + 4)));
	const step = (a, b) => 2 * Math.acos(Math.min(1, Math.abs(a.reduce((s, v, k) => s + v * b[k], 0)))) * 180 / Math.PI;
	for (let g = 0; g < clip.frameCount; g++) {
		if (c.holds[g]) { const a = wristAngles(D(g), j); assert.ok(Math.abs(a.flex) * 57.3 <= 40.5 && Math.abs(a.dev) * 57.3 <= 20.5, `frame ${g}: wrist ${(a.flex * 57.3).toFixed(1)} / ${(a.dev * 57.3).toFixed(1)} deg`); }
		if (g > 0) assert.ok(step(D(g), D(g - 1)) < 15, `frame ${g}: the hand turns ${step(D(g), D(g - 1)).toFixed(1)} deg against the forearm in one frame`);
	}
	assert.deepEqual(c.turns.map(t => [t.hand, t.prop]), [[1, "box"]], "the clip records the hold's turn (clip.js turns)");
}

// 2a. only the hand joint turns for a hold: the elbow stands where it stands with nothing held, and what rides on the
// holding hand stays fixed in it on the frames next to the hold as well (the hand turns as each frame is solved)
{
	const band = { id: "band", size: [0.06, 0.03, 0.06], at: [-0.3, 1, 0], moves: true }, ride = { band: [[0, "ride", { joint: "RightHand", of: "a", at: [0, 0.03, 0] }]] };
	const reach = [[0, "idle"], [30, "pose", { R: { on: "box", at: [-0.17, 0, 0] }, over: 14 }], [70, "pose", { R: "rest", over: 12 }]];
	const held = build(scene([box, band], 96), { a: [[0, "idle"], [30, "hold", { prop: "box", hand: "R", at: [-0.17, 0, 0], over: 14 }], [70, "release", { prop: "box" }], [72, "pose", { R: "rest", over: 12 }]], ...ride });
	const free = build(scene([box, band], 96), { a: reach, ...ride });
	const c = held.characters[0], p = held.props.find(x => x.id === "band"), at = (a, f, j, n) => Array.from(a.slice((f * NJ + j) * n, (f * NJ + j) * n + n));
	let off = 0, before = 0, elbow = 0;
	for (let f = 1; f < held.frameCount; f++) {
		const hq = at(c.quat, f, J.RightHand, 4), hp = at(c.pos, f, J.RightHand, 3), l = qRotate(qConj(hq), [0, 1, 2].map(k => p.pos[f * 3 + k] - hp[k]));
		off = Math.max(off, Math.hypot(l[0], l[1] - 0.03, l[2]));
		if (f < 44 && !c.holds[f]) before = Math.max(before, 2 * Math.acos(Math.min(1, Math.abs(qMul(qConj(at(c.quat, f, J.RightForeArm, 4)), hq)[3]))) * 180 / Math.PI);
		if (f <= 44) elbow = Math.max(elbow, Math.hypot(...at(c.pos, f, J.RightForeArm, 3).map((v, k) => v - at(free.characters[0].pos, f, J.RightForeArm, 3)[k])));
	}
	assert.ok(off < 1e-4, `the band stays on its place in the hand: ${(off * 1000).toFixed(2)} mm off`);
	assert.ok(before > 5, `the hand turns toward its hold before it takes hold: ${before.toFixed(1)} deg against the forearm`);
	// within 10 mm: the place is the palm's (engine-simple/touch.js), so the wrist goes where the palm, as the hold's turn
	// has the hand, lies on it, and the elbow with it (a reach to the same place turns the hand by the surface instead)
	assert.ok(elbow < 0.01, `the elbow stands near where a reach to the same place has it: ${(elbow * 1000).toFixed(3)} mm`);
}

// 2b. the skin finds the finger bones of a rig whose bone names carry a prefix (X Bot: mixamorig...)
{
	const root = new THREE.Bone(); root.name = "mixamorigHips";
	for (const side of ["Left", "Right"]) { const b = new THREE.Bone(); b.name = `mixamorig${side}HandMiddle1`; root.add(b); }
	const found = fingerBones(root);
	assert.equal(found.Left?.name, "mixamorigLeftHandMiddle1"); assert.equal(found.Right?.name, "mixamorigRightHandMiddle1");
}

// 3. the Studio track curls the holding hand's fingers on exactly those frames, and the skin closes that hand
{
	const clip = build(scene([box]), { a: [[0, "idle"], [6, "hold", { prop: "box", hand: "R", at: [-0.17, 0, 0], over: 10 }], [50, "release", { prop: "box" }]] });
	const track = clipTrack(clip, 0), B = track.bones.length, rot = (f, name) => { const b = track.bones.indexOf(name); return Array.from(track.rot.slice((f * B + b) * 4, (f * B + b) * 4 + 4)); };
	const holds = clip.characters[0].holds;
	const quaternion = q => ({ x: q[0], y: q[1], z: q[2], w: q[3] });
	let seen = null;
	const body = { object3D: { scale: { setScalar() {} }, updateMatrixWorld() {} }, setPose: (pos, quat, frame, grip) => { seen = grip; } };
	const fingers = { Left: { quaternion: null }, Right: { quaternion: null } };
	const bones = Array.from({ length: NJ }, () => ({ getWorldPosition: v => v.set(0, 0, 0), getWorldQuaternion: q => q.set(0, 0, 0, 1) }));
	followBones(body, bones, 1, fingers);
	for (let f = 0; f < clip.frameCount; f++) {
		fingers.Left.quaternion = quaternion(rot(f, "LeftHandMiddle1")); fingers.Right.quaternion = quaternion(rot(f, "RightHandMiddle1"));
		body.object3D.updateMatrixWorld();
		assert.deepEqual(seen, { Left: holds[f] & 1 ? 1 : 0, Right: holds[f] & 2 ? 1 : 0 }, `frame ${f}`);
	}
	assert.ok(holds.some(Boolean));
	// a clip without holds gives the bind fingers: the same track as before
	const free = build(scene([box]), { a: [[0, "idle"], [10, "walk", { to: [1, -1] }]] }), t = clipTrack(free, 0), bind = t.bones.indexOf("RightHandMiddle1");
	assert.deepEqual(Array.from(t.rot.slice(bind * 4, bind * 4 + 4)), rot(0, "RightHandMiddle1"), "an open hand keeps the bind fingers");
}
console.log("verify-hand-hold: ok");
