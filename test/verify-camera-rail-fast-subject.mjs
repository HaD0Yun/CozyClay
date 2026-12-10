#!/usr/bin/env node
// A rail camera beside a fast subject keeps up: the dolly rides the speed the
// shot asks (rail length over the shot's time) and no stored speed cap, an old
// default or one someone set, holds it back.
import assert from "node:assert/strict";
import { buildRail, buildRailFollowTrack } from "../src/camera-follow.js";
import { createCameraBlock } from "../src/camera-block.js";
import { buildShotCameraTracks } from "../src/kernel/camera-cast.js";
import { substeppedSpringStep } from "../src/kernel/camera-kernel.js";
import { readShotAuthoringDocument } from "../src/shot-authoring.js";

const FPS = 24;
const FRAMES = 96; // 4 s
const SPEED = 8; // m/s, a vehicle in town
const subject = Array.from({ length: FRAMES }, (_, f) => ({ x: (SPEED * f) / FPS, y: 1, z: 0 }));
const railPoints = [{ x: 0, z: 4 }, { x: (SPEED * (FRAMES - 1)) / FPS, z: 4 }];
const rail = buildRail(railPoints);

const body = (version, maxDollySpeed) => ({
	version,
	frameCount: FRAMES,
	waypoints: [],
	shots: [{ id: "shot-a", name: "Beside", startFrame: 0, endFrame: FRAMES - 1,
		camera: { mode: "rail", cameraRail: railPoints, followCam: { distance: 4, height: 1.2, response: 0.7, lead: 0.25, railStartMode: "head", maxDollySpeed, pitchOffsetDeg: 0, orbitOffsetDeg: 0 } } }],
});
const readFollow = (version, cap) => readShotAuthoringDocument(body(version, cap)).state.shots[0].camera.followCam;

// No cap is stored or defaulted: a body of any version drops the one it has (the old default 4, or a 0.5 the field wrote).
assert.equal("maxDollySpeed" in createCameraBlock({}).followCam, false);
for (const version of [4, 7, 8]) for (const cap of [0.5, 2.5, 4, 40]) assert.equal("maxDollySpeed" in readFollow(version, cap), false, `v${version} cap ${cap}`);
assert.equal(readShotAuthoringDocument(body(7, 4)).status, "migrated");

// The camera of the read shot stays beside the subject the whole shot, whatever cap its body had.
const planar = (track) => track.map((sample, f) => Math.hypot(sample.pos.x - subject[f].x, sample.pos.z - subject[f].z));
const worst = (values) => Math.max(...values);
const kept = planar(buildRailFollowTrack(subject, FPS, rail, readFollow(7, 0.5)));
assert.ok(worst(kept) < 4 + 0.05, `the camera stays within ${worst(kept).toFixed(3)} m of the subject (rail 4 m to the side)`);
assert.deepEqual(buildRailFollowTrack(subject, FPS, rail, { maxDollySpeed: 0.5 }), buildRailFollowTrack(subject, FPS, rail), "a cap in the params is not read");

// The stiffest response the schema allows (0.1 s) stays stable at 24 fps: no one-frame lurch and stall.
const stiffRail = buildRail([{ x: 0, z: 3 }, { x: (2 * (FRAMES - 1)) / FPS, z: 3 }]);
const stiff = buildRailFollowTrack(Array.from({ length: FRAMES }, (_, f) => ({ x: (2 * f) / FPS, y: 1, z: 0 })), FPS, stiffRail, { response: 0.1 });
const stiffSpeeds = stiff.slice(1).map((sample, f) => (sample.s - stiff[f].s) * FPS);
assert.ok(Math.max(...stiffSpeeds) < 2 * 1.5, `a 2 m/s rail at response 0.1 peaks at ${Math.max(...stiffSpeeds).toFixed(2)} m/s`);
assert.ok(stiffSpeeds.every((speed) => speed > 1), `no stalled frame inside the move: ${stiffSpeeds.slice(0, 8).map((v) => v.toFixed(2))}`);
// At omega * dt <= 0.5 (every response from 0.39 s at 24 fps) the step is the single semi-implicit step.
const omega = 4.6 / 0.7, dt = 1 / FPS, acc = omega * omega * (3 - 1) - 2 * omega * 0.5, vel = 0.5 + acc * dt;
assert.deepEqual(substeppedSpringStep(1, 0.5, 3, omega, dt), [1 + vel * dt, vel]);
// Past it the frame is that many equal steps of the same rule: nothing but the frame's inputs decides it.
const stiffOmega = 4.6 / 0.1, parts = Math.ceil((stiffOmega * dt) / 0.5);
let [stepPos, stepVel] = [1, 0.5];
for (let i = 0; i < parts; i += 1) { stepVel += (stiffOmega * stiffOmega * (3 - stepPos) - 2 * stiffOmega * stepVel) * (dt / parts); stepPos += stepVel * (dt / parts); }
assert.equal(parts, 4);
assert.deepEqual(substeppedSpringStep(1, 0.5, 3, stiffOmega, dt), [stepPos, stepVel]);

// Slow shots play the same whatever cap their body stored: a walk-pace rail with a hand turn, a head that turns to nothing,
// an aim, turned crane marks, a recorded aim or a rail range.
const walk = Array.from({ length: FRAMES }, (_, f) => ({ x: (1.2 * f) / FPS, y: 1, z: 0 }));
const walkPoints = [{ x: 0, z: 3 }, { x: 2.4, z: 3.4 }, { x: (1.2 * (FRAMES - 1)) / FPS, z: 3 }];
const slowCameras = [{}, { head: { yawDeg: 14.5, pitchDeg: -6 } }, { head: { follow: false, yawDeg: 95, pitchDeg: -12 } }, { aim: { ids: ["a"], picked: true } }, { aim: { point: { x: 2, y: 1, z: -1 } } },
	{ craneHeight: { points: [{ t: 0, height: 1.2 }, { t: 0.4, height: 2.6, yawDeg: 25, pitchDeg: -10 }, { t: 1, height: 3 }] } },
	{ aimTake: { startFrame: 6, samples: Array.from({ length: 20 }, (_, i) => ({ yaw: 0.1 + i * 0.01, pitch: -0.05 })) } }, { railFollow: { mode: "range", startFrame: 12, endFrame: 80 } }];
for (const extra of slowCameras) {
	const stored = (cap) => ({ version: 8, frameCount: FRAMES, waypoints: [], shots: [{ id: "shot-a", name: "Walk", startFrame: 0, endFrame: FRAMES - 1,
		camera: { mode: "rail", cameraRail: walkPoints, followCam: { distance: 3, height: 1.6, response: 0.7, lead: 0.25, railStartMode: "head", maxDollySpeed: cap, pitchOffsetDeg: 0, orbitOffsetDeg: 0 }, ...extra } }] });
	const samples = (cap) => buildShotCameraTracks({ shots: readShotAuthoringDocument(stored(cap)).state.shots, subjectTrack: walk, fps: FPS, aimAt: (id, f) => ({ ...walk[f], y: 1.3 }) });
	assert.ok(samples(4).filter(Boolean).length >= 69, JSON.stringify(extra));
	assert.deepEqual(samples(0.5), samples(40), `a slow rail plays the same with any stored cap: ${JSON.stringify(extra)}`);
}

console.log(`verify-camera-rail-fast-subject: ok (8 m/s subject: widest gap ${worst(kept).toFixed(3)} m with a stored 0.5 m/s cap)`);
