#!/usr/bin/env node
import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";

function run(kind) {
	let calls = 0;
	const source = createSource(({ THREE: T }) => {
		const scene = new T.Scene(), camera = new T.PerspectiveCamera(40, 16 / 9, .1, 400);
		const base = { scene, camera, frames: 240, fps: 24, cuts: [{ name: "A", start: 0 }] };
		if (kind === "shot") {
			return {
				...base,
				shot(f, cut, progress) {
					calls++;
					camera.position.set(progress * 3, 1 + cut, 8 - progress);
					camera.lookAt(0, 0, 0);
					return [camera.position.x, camera.position.y, camera.position.z, 0, 0, 0, 40];
				},
			};
		}
		return {
			...base,
			cameraFrame(f, cut) {
				calls++;
				camera.position.set(f / 24, cut, 8);
				camera.lookAt(0, 0, 0);
			},
		};
	});
	const first = source.sampleShot("A", 0, 239);
	const afterFirst = calls;
	const second = source.sampleShot("A", 0, 239);
	assert.deepEqual(second.cameraKeys, first.cameraKeys, kind + " cached keys preserve framing");
	assert.deepEqual(second.camera, first.camera, kind + " cached keys preserve rail controls");
	assert.equal(calls - afterFirst, 1, kind + " cache only restores the final camera frame");
	const beforeEdit = calls;
	source.camera.position.x += 99;
	const afterEdit = source.sampleShot("A", 0, 239);
	assert.deepEqual(afterEdit.cameraKeys, first.cameraKeys, kind + " external edits invalidate stale keys");
	assert.equal(calls - beforeEdit, kind === "shot" ? 240 : 9, kind + " external edits resample every requested frame");
	source.dispose();
	return afterFirst;
}

assert.equal(run("shot"), 240, "shot sampling visits each frame once");
assert.equal(run("cameraFrame"), 9, "cameraFrame sampling visits the endpoints and seven probes once");
console.log("PASS camera sampling cache preserves keys and avoids repeated callbacks");
