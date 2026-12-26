import assert from "node:assert/strict";
import { createShot, cutAtFrame, reorderShot } from "../src/cuts.js";
import { withOwnMove } from "../src/shot-split.js";
import { beginEdgeDrag, edgeDragFrame } from "../src/motion/shot-edge-drag.js";
import { createCameraBlock } from "../src/camera-block.js";
import { buildShotCameraTracks } from "../src/camera-direction.js";
import { sampleAt } from "../src/sample-at.js";

const framing = (x, yaw = 0) => ({ pos: { x, y: 1.6, z: 5 }, yaw, pitch: 0, fovDeg: 40 });
const key = (frame, x, yaw) => ({ id: "k" + frame, frame, framing: framing(x, yaw) });
const scene = { frameCount: 96, filmback: { sensorId: "full-frame", aspectRatio: 16 / 9 }, subject: { x: 0, z: 0 } };
const far = (a, b) => Math.hypot(a.pos.x - b.pos.x, a.pos.y - b.pos.y, a.pos.z - b.pos.z);

// A cut in the middle of a move adds a cut and nothing else.
const moving = createShot("Move", 0, 47, [key(0, -3, 0.4), key(40, 3, -0.4)]);
const play = (cameraKeys, frame) => sampleAt(scene, { ...moving, cameraKeys }, frame).camera;
for (const at of [1, 13, 24, 39, 40, 41, 47]) {
	const halves = cutAtFrame([moving], moving.id, at, play(moving.cameraKeys, at)).map(half => withOwnMove(half, moving, { play }));
	assert.equal(halves.length, 2);
	for (let frame = 0; frame < 48; frame++) {
		const half = halves[frame < at ? 0 : 1];
		assert.ok(far(sampleAt(scene, half, frame).camera, play(moving.cameraKeys, frame)) < 0.01, `cut at ${at}: frame ${frame} is as it was`);
	}
	assert.ok(halves.every(half => half.cameraKeys.every(k => k.frame >= half.startFrame && k.frame <= half.endFrame)));
}
const still = createShot("Still", 0, 47, [key(0, 1), key(40, 1)]);
const halfStill = cutAtFrame([still], still.id, 24, framing(1))[0];
assert.equal(withOwnMove(halfStill, still, { play }), halfStill, "a camera that stands still needs no keys of its own");
// So does a cut of a drawn rail, with its line, its height and its pace shared out. The height is on a spring that starts anew: it may trail for a moment.
const camera = createCameraBlock({ mode: "rail", cameraRail: [{ x: -4, z: 4 }, { x: 0, z: 6 }, { x: 4, z: 3 }], aim: { point: { x: 0, y: 1, z: 0 } }, focalMm: 35,
	craneHeight: { points: [{ t: 0, height: 1 }, { t: 0.5, height: 1.8 }, { t: 1, height: 1.2 }] } });
const ride = { ...createShot("Ride", 0, 95, []), camera };
const track = shots => buildShotCameraTracks({ shots, subjectTrack: Array.from({ length: 96 }, () => null), fps: 24, filmback: scene.filmback });
const whole = track([ride]);
for (const at of [6, 30, 48, 80]) {
	const halves = cutAtFrame([ride], ride.id, at, framing(0)).map(half => withOwnMove(half, ride, { play, track: whole }));
	const shown = { ...scene, cameraTrack: track(halves) };
	for (let frame = 0; frame < 96; frame++) {
		const { camera: now } = sampleAt(shown, halves[frame < at ? 0 : 1], frame);
		assert.ok(far(now, whole[frame]) < 0.08, `rail cut at ${at}: frame ${frame} is ${far(now, whole[frame]).toFixed(3)} m away`);
	}
}
console.log("PASS a split shot moves as it did");

// A shot dragged along the timeline changes places with the ones it is taken past; the others keep their lengths.
const row = [createShot("A", 0, 47, [key(0, 0)]), createShot("B", 48, 95, [key(48, 1)]), createShot("C", 96, 119, [key(96, 2)])];
const order = shots => shots.map(({ name, startFrame, endFrame }) => `${name}${startFrame}-${endFrame}`).join(" ");
assert.equal(reorderShot(row, row[0].id, 30, 120), row, "frames that are taken stay taken for whoever names them");
assert.equal(order(reorderShot(row, row[0].id, 30, 120, true)), "B0-47 A48-95 C96-119");
assert.equal(order(reorderShot(row, row[0].id, 72, 120, true)), "B0-47 C48-71 A72-119");
assert.equal(order(reorderShot(row, row[2].id, 60, 120, true)), "A0-47 C48-71 B72-119");
assert.equal(reorderShot(row, row[0].id, 10, 120, true), row, "not past the middle of the next one: nothing moves");
assert.equal(reorderShot(row, row[0].id, 30, 120, true)[1].cameraKeys[0].frame, 48, "its keys go with it");
console.log("PASS dragged shots change places");

// The edge of a shot stays under the spot it was grabbed at and stops at its neighbour.
const lane = { pointerId: 1, left: 0, width: 1190, displayFrameCount: 120 };
const edge = beginEdgeDrag(row, 0, "end", lane, 440, 120);
assert.deepEqual([440, 430, 420, 900].map(x => edgeDragFrame(edge, x)), [47, 46, 45, 47]);
console.log("PASS an edge neither jumps nor leaves a gap");
