#!/usr/bin/env node
import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";
import { layoutCameraKeys } from "../src/scene-node/camera-keys.js";
import { createCameraBlock, removeCameraRail, updateCameraBlock } from "../src/camera-block.js";
import { buildShotCameraTracks } from "../src/camera-direction.js";
import { buildRail, prepareRailBend, railPoint } from "../src/camera-follow.js";
import { cameraMoveAt, shortestArc } from "../src/camera-move.js";
import { railFromKeys } from "../src/keyed-rail.js";
import { sampleAt } from "../src/sample-at.js";
import { cutAtFrame, resizeShot, reorderShot, duplicateShot } from "../src/cuts.js";
import { flatTiming } from "../src/speed-envelope.js";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

// The source has no cast or explicit rail. One cut moves out and back
// without naming any key, another mixes tight shake keys with a smooth move.
function sceneFactory({ THREE }) {
	const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera();
	return {
		scene, camera, fps: 24, frames: 112,
		cuts: [{ name: "Arc", start: 0 }, { name: "Push", start: 41, keys: [50, 55, 56, 57, 58, 59, 77] },
			{ name: "Pan", start: 81, keys: [95] }, { name: "Flash", start: 105 }],
		frame(f, viewFrame, cut) {
			const t = (f - 41) / 39;
			if (cut === 0) camera.position.set(4 * Math.sin(Math.PI * f / 40), 3, 9);
			else if (cut === 1) camera.position.set(t * 5, 1.2 + t + Math.sin(f) * .1, 14 - 4 * t);
			else camera.position.set(cut === 2 ? 1 : f, 3, 6);
			camera.rotation.set(0.1 * Math.sin(t), 0.1 * t, t * 0.05, "YXZ");
			camera.fov = 34 + 3 * t;
		},
	};
}
const source = createSource(sceneFactory);
const doc = source.createDocument();
const shotsOf = data => data.scenes[0].shotDocument.shots;
const shots = shotsOf(doc), [, push] = shots;
const roundTrip = data => readSceneDocument(serializeSceneDocument(data)).document;
assert.deepEqual(shots.map(s => s.camera.mode), ["rail", "rail", "keys", "keys"]);
assert.ok(shots[0].camera.cameraRail.some(p => p.x > 3));
assert.ok(push.camera.craneHeight.points.length >= 3 && push.camera.craneHeight.points.length < 8);
assert.deepEqual(layoutCameraKeys(push, 10), []);
assert.equal(layoutCameraKeys(shots[2], 10).length, 3);
assert.equal(serializeSceneDocument(roundTrip(doc)), serializeSceneDocument(doc));

function play(list) {
	const frameCount = Math.max(...list.map(s => s.endFrame)) + 1;
	const subjectTrack = Array(frameCount).fill(null);
	const cameraTrack = buildShotCameraTracks({ shots: list, subjectTrack, fps: 24 });
	return frame => {
		const shot = list.find(s => frame >= s.startFrame && frame <= s.endFrame);
		return sampleAt({ frameCount, cameraTrack, cameraAnchorTrack: subjectTrack }, shot, frame).camera;
	};
}
function compare(a, b, epsilon = 1e-9) {
	assert.ok(a && b);
	for (const axis of ["x", "y", "z"]) assert.ok(Math.abs(a.pos[axis] - b.pos[axis]) <= epsilon, axis);
	assert.ok(Math.abs(shortestArc(a.yaw, b.yaw)) <= epsilon);
	for (const field of ["pitch", "fovDeg", "rollDeg"]) assert.ok(Math.abs((a[field] ?? 0) - (b[field] ?? 0)) <= epsilon, field);
}
const original = play(shots);
for (const shot of shots) {
	for (let f = shot.startFrame; f <= shot.endFrame; f++) {
		compare(original(f), cameraMoveAt(shot.cameraKeys, { x: 0, z: 0 }, f));
	}
}
console.log("PASS moving source cuts get editable rails without changing pose, lens or roll");

const animated = [];
const separated = createSource(args => {
	const scene = sceneFactory(args);
	return { ...scene, poster: 52,
		cameraFrame: (f, cut) => scene.frame(f, f, cut),
		frame(f) { animated.push(f); },
	};
});
const splitShots = shotsOf(separated.createDocument());
assert.deepEqual(animated, [52], "rail construction only runs the full scene at the poster");
const fastCamera = play(splitShots);
for (let f = 0; f < 112; f++) compare(original(f), fastCamera(f));
separated.seek(52);
separated.seek(56);
assert.deepEqual(animated, [52, 56], "a camera sample does not skip the first real seek");
console.log("PASS independent camera sampling preserves every rail frame with one full pose");

const still = createSource(({ THREE }) => ({ scene: new THREE.Scene(), camera: new THREE.PerspectiveCamera() }));
assert.equal(shotsOf(still.createDocument())[0].cameraKeys.length, 2, "no extra markers for a static camera");
const railWith = xs => railFromKeys({ startFrame: 0, endFrame: 239,
	cameraKeys: xs.map((x, frame) => ({ frame, framing: { pos: { x, y: 1, z: 4 } } })) });
const spike = railWith(Array.from({ length: 240 }, (_, f) => f === 17 ? 4 : 0));
assert.ok(spike.cameraRail.length <= 64 && spike.cameraRail.some(p => p.x === 4));
const tiny = railWith([0, .2]);
const grip = prepareRailBend(tiny.cameraRail, { x: .1, z: 4 }, tiny.craneHeight.points, 1);
assert.deepEqual(grip.weights, [0, 1, 0], "even a 20 cm push bends in the middle");
const mutableKeys = [0, 1, 2].map((x, frame) => ({ frame, framing: { pos: { x, y: 1, z: 4 } } }));
const mutableShot = { startFrame: 0, endFrame: 239, cameraKeys: mutableKeys };
const cachedRail = railFromKeys(mutableShot);
mutableKeys[1].framing.yaw = 0.4;
assert.deepEqual(railFromKeys(mutableShot).cameraRail, cachedRail.cameraRail, "head edits reuse the keyed rail geometry");
mutableKeys[1].framing.pos.x = 4;
assert.notDeepEqual(railFromKeys(mutableShot).cameraRail, cachedRail.cameraRail, "in-place position edits invalidate the keyed rail cache");
const independentRail = railFromKeys(mutableShot);
independentRail.cameraRail[1].x += 1;
assert.notEqual(independentRail.cameraRail[1].x, railFromKeys(mutableShot).cameraRail[1].x, "cached rail patches do not share editable points");
console.log("PASS static, per-frame and short-distance camera moves retain useful controls");

const edited = structuredClone(doc);
const shot = shotsOf(edited)[1], rail = buildRail(shot.camera.cameraRail);
const marks = shot.camera.craneHeight.points;
const bend = prepareRailBend(shot.camera.cameraRail, railPoint(rail, rail.length / 2), marks, 2);
shot.camera.cameraRail = bend.startControls.map((p, i) => ({ x: p.x + bend.weights[i], z: p.z }));
marks[2].height += .6;
marks[2].yawDeg = 4;
const modified = play(shotsOf(roundTrip(edited)));
assert.ok(modified(61).pos.x > original(61).pos.x + .2);
assert.ok(modified(61).pos.y > original(61).pos.y + .4);
assert.ok(modified(61).yaw > original(61).yaw + .03);
assert.equal(modified(61).fovDeg, original(61).fovDeg);
for (const f of [0, 40, 41, 80, 81, 111]) compare(original(f), modified(f));
assert.deepEqual(push.cameraKeys, shot.cameraKeys);
const speed = flatTiming();
speed.envelopes[0][0] = 12;
const retimed = { ...shot, camera: updateCameraBlock(shot.camera, { dollyTiming: speed }) };
const fast = play([retimed]);
assert.ok(fast(48).pos.x > modified(48).pos.x);
compare(fast(80), original(80));
console.log("PASS rail bends, height, turns and timing survive serialization and stay inside the cut");

const divided = cutAtFrame([retimed], retimed.id, 64, fast(64));
const short = resizeShot([retimed], retimed.id, "start", 75, 112);
const resized = resizeShot([retimed], retimed.id, "end", 71, 112);
for (const parts of [divided, short, resized]) {
	const result = play(parts);
	for (const part of parts) {
		assert.equal(part.camera.mode, part.endFrame - part.startFrame < 9 ? "keys" : "rail");
		for (let f = part.startFrame; f <= part.endFrame; f++) compare(result(f), fast(f), .00101);
	}
}
const moved = reorderShot([retimed], retimed.id, 0, 112);
compare(play(moved)(5), fast(46));
const copied = duplicateShot([retimed], retimed.id, 160).find(s => s.id !== retimed.id);
compare(play([copied])(copied.startFrame + 9), fast(50));
console.log("PASS splitting, trimming, moving and duplicating a rail preserve the retained motion");

const legacy = roundTrip(doc), old = shotsOf(legacy);
old[1].camera = createCameraBlock();
old[1].name = "My shot";
const saved = structuredClone(old[1]);
source.restoreRails(legacy);
assert.ok(old[1].camera.keyedRail);
assert.equal(old[1].name, saved.name);
assert.deepEqual(old[1].cameraKeys, saved.cameraKeys);
old[1].camera = removeCameraRail(old[1].camera);
const removed = roundTrip(legacy);
source.restoreRails(removed);
assert.equal(shotsOf(removed)[1].camera.mode, "keys");
assert.equal(layoutCameraKeys(shotsOf(removed)[1], 10).length, push.cameraKeys.length);
for (const change of [
	s => s.cameraKeys[1].framing.pos.x++,
	s => s.cameraKeys[2].frame++,
	s => s.endFrame--,
	s => { s.camera = createCameraBlock({ mode: "rail", cameraRail: [{ x: 0, z: 2 }, { x: 1, z: 3 }] }); },
]) {
	old[1] = structuredClone(saved);
	change(old[1]);
	const snapshot = structuredClone(old);
	source.restoreRails(legacy);
	assert.deepEqual(old, snapshot);
}
console.log("PASS only untouched legacy moves gain rails and deletion restores editable keys");

// Heavy immutable geometry can be borrowed while the old version is still
// drawing. A throw half way through an update must only release its own hold.
{
	const pool = new Map();
	let builds = 0, frees = 0;
	function cached(key, fail = false, alternate = false) {
		return createSource(({ THREE, geometry }) => {
			const make = () => {
				builds++;
				const shape = new THREE.BoxGeometry();
				shape.addEventListener("dispose", () => frees++);
				return shape;
			};
			const builder = alternate ? () => new THREE.SphereGeometry() : make;
			const shape = geometry(key, builder);
			assert.equal(geometry(key, builder), shape);
			if (fail) throw new Error("incomplete edit");
			const scene = new THREE.Scene();
			const mesh = new THREE.Mesh(shape);
			mesh.name = "cached";
			scene.add(mesh);
			return { scene };
		}, "en", pool);
	}
	const first = cached("grid:16");
	assert.throws(() => cached("grid:16", true), /incomplete edit/);
	const second = cached("grid:16");
	first.dispose();
	first.dispose();
	assert.equal(builds, 1);
	assert.equal(frees, 0);
	const other = cached("grid:32");
	const modified = cached("grid:16", false, true);
	assert.equal(pool.size, 3, "changing the key or builder invalidates the cached value");
	assert.equal(builds, 2);
	second.dispose();
	assert.equal(frees, 1);
	other.dispose();
	modified.dispose();
	assert.equal(frees, 2);
	assert.equal(pool.size, 0);
	assert.throws(() => createSource(({ geometry }) => geometry("wrong", () => 7)), /BufferGeometry/);
	console.log("PASS geometry reuse across updates, rollback, key changes and final disposal");
}

{
	let position;
	const broken = createSource(({ THREE }) => ({
		scene: new THREE.Scene(),
		frame(f) {
			position = f;
			if (f === 49) throw new Error("interrupted sample");
		},
	}));
	broken.seek(22);
	assert.throws(() => broken.seek(49), /interrupted sample/);
	broken.seek(22);
	assert.equal(position, 22, "a failed sample invalidates the last successful frame");
	broken.dispose();
}
