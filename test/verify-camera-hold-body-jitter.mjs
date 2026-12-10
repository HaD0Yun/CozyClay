// #1455: a following rail whose dolly runs close by its subjects must not shake. holdBody finds its aim by a search
// that turns by the joints' box; where the joints span too wide a turn from where the camera stands (or one is behind
// the lens) the search does not come to rest, and what it had reached changed wildly from frame to frame: the camera
// swung tens of degrees per frame. Such a frame now asks for no correction. A frame whose search does rest keeps
// its aim: a body that fits is held, and joints too wide for the picture stay in it, centred on the mean of the
// frames around, so the aim neither steps with every move of the box's middle nor where the centring comes and goes.
import assert from "node:assert/strict";
import { buildShotCameraTracks, createShotSubjectBodies, shotSubjectTrack } from "../src/kernel/camera-cast.js";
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
// The rail's own aim follows the pair's middle as the dolly winds past: that is the motion the shot has.
const own = jerk(plain, "yaw"), ownTilt = jerk(plain, "pitch");
assert(own < 8, `the rail's own pan, second difference ${own.toFixed(2)} deg`);
// Before #1455 the held camera's pan jumped 133 deg and its tilt 50 deg between frames. Holding adds no step of its own
// now, however calm the rail is: also not where the pair comes to fit a quarter turn and is centred from there on.
const pan = jerk(held, "yaw"), tilt = jerk(held, "pitch");
assert(pan <= own + 0.5, `the held camera's largest pan step is the rail's own: ${pan.toFixed(2)} vs ${own.toFixed(2)} deg`);
assert(tilt <= ownTilt + 0.5, `and its largest tilt step too: ${tilt.toFixed(2)} vs ${ownTilt.toFixed(2)} deg`);
const turned = Math.max(...held.map((sample, f) => Math.abs(wrap(sample.yaw - plain[f].yaw)))) / DEG;
assert(turned > 5, `where an aim can centre the pair the held camera turns to it: ${turned.toFixed(1)} deg from the rail's own aim`);
// The pair's middle stays in the picture, across (before, it left the picture).
const across = Math.max(...held.map((sample, f) => { const p = subjects[f], d = [p.x - sample.pos.x, p.z - sample.pos.z];
	return Math.abs(d[0] * Math.cos(sample.yaw) - d[1] * Math.sin(sample.yaw)) / (Math.abs(-d[0] * Math.sin(sample.yaw) - d[1] * Math.cos(sample.yaw)) * tanV * lens.aspect); }));
assert(across < 1, `the subjects' middle stays in the picture: ${across.toFixed(3)} of the half width`);

// Joints too wide for the picture, where the search rests, stay in it: a long lens 12 m away (a picture 1.26 m high) on a
// figure 1.7 m tall that rises 3 m. The camera's own aim stays at chest height above the floor and would lose the figure.
const far = { fovDeg: 6, aspect: 16 / 9 }, farLens = { tanV: Math.tan((far.fovDeg * DEG) / 2), aspect: far.aspect };
const figure = (lift, top = 1.7) => [top, 1.5, 1.2, 0.95, 0.5, 0.05].flatMap((y) => [[-0.2, y + lift, 0], [0.2, y + lift, 0]]);
const fixed = Array.from({ length: 96 }, (_, f) => ({ pos: { x: 0.4 * Math.sin(f / 30), y: 1.6, z: 12 }, yaw: Math.atan2(0.4 * Math.sin(f / 30), 12), pitch: Math.atan2(1.35 - 1.6, 12) }));
/** the framed camera, how far the figure reaches either side of the picture's middle (half pictures) and the largest tilt step */
const frame = (figures) => {
	const framed = holdBody(fixed, figures, { ...far, dolly: false, fps }), boxes = framed.map((sample, f) => screenBox(sample, figures[f], farLens));
	assert(boxes.every((box) => box && box.yMax - box.yMin > 2), "the figure is taller than the picture at every frame (the case under test)");
	return { reach: Math.min(...boxes.map((box) => Math.min(-box.yMin, box.yMax))), step: jerk(framed, "pitch") };
};
/** the largest step the middle of the figures' box takes, as the tilt that would centre it exactly */
const middleStep = (figures) => {
	const tilts = figures.map((points) => { const ys = points.map((p) => p[1]); return Math.atan2((Math.max(...ys) + Math.min(...ys)) / 2 - 1.6, 12); });
	return Math.max(...tilts.slice(1, -1).map((a, i) => Math.abs(tilts[i + 2] - 2 * a + tilts[i]))) / DEG;
};
const rise = frame(fixed.map((_, f) => { const k = Math.min(1, Math.max(0, (f - 20) / 30)); return figure(3 * k * k * (3 - 2 * k)); }));
assert(rise.reach > 0.5, `the picture stays on the figure as it rises: the figure reaches ${rise.reach.toFixed(2)} half pictures either side of the picture's middle`);
assert(rise.step < 0.5, `and the tilt that keeps it there takes no jerk: ${rise.step.toFixed(2)} deg`);
// The box's middle may step every frame (here its top joint is 0.4 m higher on every other frame: a tilt step of 1.9 deg
// each frame, were it centred exactly). The aim takes the mean over the easing's 21 frames: a twenty-first of that step.
const flicker = fixed.map((_, f) => figure(0, f % 2 ? 2.1 : 1.7)), flickering = frame(flicker), boxStep = middleStep(flicker);
assert(boxStep > 1.5, `the box's middle steps ${boxStep.toFixed(2)} deg a frame (the case under test)`);
assert(flickering.step < boxStep / 10, `the aim does not step with the box's middle: ${flickering.step.toFixed(3)} against ${boxStep.toFixed(2)} deg`);
assert(flickering.reach > 0.5, `and the picture stays on the figure: ${flickering.reach.toFixed(2)} half pictures either side`);

// A body that can be held still is: one standing person framed from 3 m with a tilt that leaves the feet out.
const one = [{ pos: { x: 0, y: 1.6, z: 3 }, yaw: 0, pitch: 0.25 }];
const body = [bodyAt(0).slice(0, sk.names.length)];
const before = screenBox(one[0], body[0], { tanV, aspect: lens.aspect }), after = screenBox(holdBody(one, body, { ...lens, fps })[0], body[0], { tanV, aspect: lens.aspect });
assert(before.yMin < -1, "the tilted camera loses the feet");
assert(after.yMin >= -1 && after.yMax <= 1 && after.xMin >= -1 && after.xMax <= 1, "holdBody brings the whole body back into the picture");
console.log(`verify-camera-hold-body-jitter: ok (pan ${pan.toFixed(2)} deg, own ${own.toFixed(2)} deg, tilt ${tilt.toFixed(2)} deg, own ${ownTilt.toFixed(2)} deg, turned ${turned.toFixed(1)} deg, middle ${across.toFixed(3)}, rising figure reach ${rise.reach.toFixed(2)} step ${rise.step.toFixed(2)} deg, flicker ${flickering.step.toFixed(3)} of ${boxStep.toFixed(2)} deg)`);
