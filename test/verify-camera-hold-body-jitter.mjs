// #1455: a following rail whose dolly runs close by its subjects must not shake. holdBody finds its aim by a search
// that turns by the joints' box; where the joints span too wide a turn from where the camera stands (or one is behind
// the lens) the search does not come to rest, and what it had reached changed wildly from frame to frame: the camera
// swung tens of degrees per frame. Such a frame now asks for no correction. A frame whose search does rest keeps
// its aim: a body that fits is held, and joints too wide for the picture stay centred in it.
import assert from "node:assert/strict";
import { buildShotCameraTracks, createShotSubjectBodies, shotSubjectTrack } from "../src/camera-direction.js";
import { createCameraBlock } from "../src/camera-block.js";
import { holdBody, screenBox } from "../src/camera-hold-body.js";
import { skeletonFor } from "../src/motion3/rigs/index.js";
import { restState, toLocal } from "../src/motion3/compiler/skeleton.js";

const DEG = Math.PI / 180, F = 120, fps = 24, lens = { fovDeg: 45, aspect: 16 / 9 }, tanV = Math.tan((lens.fovDeg * DEG) / 2);
const sk = skeletonFor("x-bot-tpose"), rest = toLocal(sk, restState(sk));
const quats = new Float32Array(F * rest.quats.length * 4), hips = new Float32Array(F * 3);
for (let f = 0; f < F; f += 1) {
	rest.quats.forEach((q, b) => quats.set(q, (f * rest.quats.length + b) * 4));
	hips.set(rest.hips, f * 3);
}
const standing = { schema: "cozyclay.take.v3", frameCount: F, frames: F, rig: "x-bot-tpose", bones: sk.names.slice(), rot: quats, hips };
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const jerk = (track, key) => Math.max(...track.slice(1, -1).map((s, i) => Math.abs(wrap(track[i + 2][key] - s[key]) - wrap(s[key] - track[i][key])))) / DEG;

// Two people standing 3.5 m apart; the rail winds between them, a metre or two from each, at 1.95 m.
const rail = [{ x: -0.6, z: -3.4 }, { x: 0, z: -3.06 }, { x: 0.43, z: -3.87 }, { x: 1.1, z: -4.0 }, { x: 1.8, z: -3.0 }, { x: 3.9, z: -3.6 }];
const shot = { id: "shot-near", startFrame: 0, endFrame: F - 1, subjectIds: ["a", "b"], cameraKeys: [],
	camera: createCameraBlock({ mode: "rail", cameraRail: rail, followCam: { distance: 2.5, height: 1.95, pitchOffsetDeg: -9, orbitOffsetDeg: -128 } }) };
const cast = { characters: [{ id: "a", model: "x-bot-tpose", x: -0.5, y: 0, z: -4.2, rot: 0, scale: 1 }, { id: "b", model: "x-bot-tpose", x: 2.5, y: 0, z: -2.5, rot: 180, scale: 1 }],
	objects: [], shots: [shot], frameCount: F, fps, activeId: "a", clipOf: () => standing };
const subjects = shotSubjectTrack(cast), bodyAt = createShotSubjectBodies(cast);
const build = (body) => buildShotCameraTracks({ shots: [shot], subjectTrack: subjects, fps, filmback: { aspectRatio: lens.aspect }, fovDeg: lens.fovDeg, ...(body ? { bodyAt } : {}) });
const held = build(true), plain = build(false);
const holdable = held.filter((sample, f) => { const box = screenBox(sample, bodyAt(f), { tanV, aspect: lens.aspect }); return box && box.xMax - box.xMin <= 2 && box.yMax - box.yMin <= 2; }).length;
assert.equal(holdable, 0, "from this rail the two bodies never fit the picture (the case under test)");
// The rail's own pan follows the pair's middle as the dolly winds past: that is the motion the shot has.
const own = jerk(plain, "yaw");
assert(own < 8, `the rail's own pan, second difference ${own.toFixed(2)} deg`);
// Before #1455 the held camera's pan jumped 133 deg and its tilt 50 deg between frames.
const pan = jerk(held, "yaw"), tilt = jerk(held, "pitch");
assert(pan < own + 2, `the held camera pans about as the rail's own aim does: ${pan.toFixed(2)} vs ${own.toFixed(2)} deg`);
assert(tilt < 5, `nor tilts in jerks: ${tilt.toFixed(2)} deg`);
// The pair's middle stays in the picture, across (before, it left the picture).
const across = Math.max(...held.map((sample, f) => { const p = subjects[f], d = [p.x - sample.pos.x, p.z - sample.pos.z];
	return Math.abs(d[0] * Math.cos(sample.yaw) - d[1] * Math.sin(sample.yaw)) / (Math.abs(-d[0] * Math.sin(sample.yaw) - d[1] * Math.cos(sample.yaw)) * tanV * lens.aspect); }));
assert(across < 1, `the subjects' middle stays in the picture: ${across.toFixed(3)} of the half width`);

// Joints too wide for the picture, where the search rests, stay centred: a long lens 12 m away (a picture 1.26 m high) on a
// figure 1.7 m tall that rises 3 m. The camera's own aim stays at chest height above the floor and would lose the figure.
const far = { fovDeg: 6, aspect: 16 / 9 }, farLens = { tanV: Math.tan((far.fovDeg * DEG) / 2), aspect: far.aspect };
const figure = (lift) => [1.7, 1.5, 1.2, 0.95, 0.5, 0.05].flatMap((y) => [[-0.2, y + lift, 0], [0.2, y + lift, 0]]);
const rise = Array.from({ length: 96 }, (_, f) => { const k = Math.min(1, Math.max(0, (f - 20) / 30)); return figure(3 * k * k * (3 - 2 * k)); });
const fixed = rise.map((_, f) => ({ pos: { x: 0.4 * Math.sin(f / 30), y: 1.6, z: 12 }, yaw: Math.atan2(0.4 * Math.sin(f / 30), 12), pitch: Math.atan2(1.35 - 1.6, 12) }));
const framed = holdBody(fixed, rise, { ...far, dolly: false, fps });
const boxes = framed.map((sample, f) => screenBox(sample, rise[f], farLens));
assert(boxes.every((box) => box && box.yMax - box.yMin > 2), "the figure is taller than the picture at every frame (the case under test)");
const offCentre = Math.max(...boxes.map((box) => Math.abs(box.yMin + box.yMax) / 2));
assert(offCentre < 1e-3, `the figure stays centred up and down as it rises: its middle at most ${offCentre.toFixed(4)} of the half height from the picture's`);
const riseTilt = jerk(framed, "pitch");
assert(riseTilt < 0.5, `and the tilt that keeps it there is the rise's own, not a jerk: ${riseTilt.toFixed(2)} deg`);

// A body that can be held still is: one standing person framed from 3 m with a tilt that leaves the feet out.
const one = [{ pos: { x: 0, y: 1.6, z: 3 }, yaw: 0, pitch: 0.25 }];
const body = [bodyAt(0).slice(0, sk.names.length)];
const before = screenBox(one[0], body[0], { tanV, aspect: lens.aspect }), after = screenBox(holdBody(one, body, { ...lens, fps })[0], body[0], { tanV, aspect: lens.aspect });
assert(before.yMin < -1, "the tilted camera loses the feet");
assert(after.yMin >= -1 && after.yMax <= 1 && after.xMin >= -1 && after.xMax <= 1, "holdBody brings the whole body back into the picture");
console.log(`verify-camera-hold-body-jitter: ok (pan ${pan.toFixed(2)} deg, own ${own.toFixed(2)} deg, tilt ${tilt.toFixed(2)} deg, middle ${across.toFixed(3)}, far figure off centre ${offCentre.toFixed(4)}, its tilt ${riseTilt.toFixed(2)} deg)`);
