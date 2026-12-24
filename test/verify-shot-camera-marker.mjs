// The shot camera's marker in the editor view, and how fine the view is drawn while its own camera moves.
import assert from "node:assert/strict";
import * as THREE from "three";
import { applyCameraOptics } from "../src/camera-optics.js";
import { shotCameraBody } from "../src/scene-node/shot-camera-body.js";
import { BORDER, cornerMarks, pictureMatrix, sightLines } from "../src/scene-node/shot-camera-view.js";
import { createMovingQuality } from "../src/scene-node/moving-quality.js";

// The frame drawn in the scene is the edge of the picture the camera takes: every corner lands on a corner of it.
for (const [fov, aspect] of [[25, 16 / 9], [52, 2.39], [40, 1], [70, 9 / 16]]) {
	for (const optics of [null, { shiftX: 0.3 }, { shiftX: -0.2, shiftY: 0.45 }]) {
		const camera = new THREE.PerspectiveCamera(fov, aspect, 0.1, 100);
		camera.position.set(2, 1.6, -3);
		camera.rotation.set(-0.2, 0.7, 0.1, "YXZ");
		camera.updateMatrixWorld();
		applyCameraOptics(camera, optics);
		const toWorld = pictureMatrix(new THREE.Matrix4(), fov, aspect, optics, 1.6).premultiply(camera.matrixWorld);
		for (const [x, y, z] of BORDER) {
			const seen = new THREE.Vector3(x, y, z).applyMatrix4(toWorld).project(camera);
			assert.ok(Math.abs(seen.x - x) < 1e-6 && Math.abs(seen.y - y) < 1e-6, `fov ${fov}, ratio ${aspect}, ${JSON.stringify(optics)}: ${seen.toArray()}`);
		}
	}
}

// A corner's two strokes are as long across as they are down, whatever the ratio.
for (const aspect of [16 / 9, 9 / 16]) {
	const [a, b, c, d] = cornerMarks(aspect);
	assert.ok(Math.abs(Math.abs(a[0] - b[0]) * aspect - Math.abs(c[1] - d[1])) < 1e-9);
}
assert.equal(sightLines("#fff", false).points.length, 8, "four lines to the corners");
assert.equal(sightLines("#fff", true).points.length, 16, "a picked camera's lines go on past the frame");

const body = shotCameraBody();
body.computeBoundingBox();
assert.ok(body.attributes.color.count === body.attributes.position.count, "every vertex carries its shade");
assert.ok(body.boundingBox.min.z < -0.1 && body.boundingBox.max.z > 0.2, "the eye is inside the lens and the body is behind it");

/* While the camera moves */
function machine(frameMs) {
	let time = 0, ratio = 2;
	const gl = { getPixelRatio: () => ratio, setPixelRatio: (value) => { ratio = value; } };
	const quality = createMovingQuality(gl, { now: () => time, next: (done) => { time += frameMs; done(); } });
	return { quality, ratio: () => ratio, wait: (ms) => { time += ms; } };
}
{
	const quick = machine(16);
	for (let i = 0; i < 60; i++) assert.equal(quick.quality(true), true);
	assert.equal(quick.ratio(), 2, "a machine that keeps up draws every pixel while the camera moves");
}
{
	const slow = machine(50), drawn = [];
	for (let i = 0; i < 8; i++) drawn.push(slow.quality(true));
	assert.equal(slow.ratio(), 1, "one that falls behind draws fewer");
	assert.equal(drawn.lastIndexOf(true) < drawn.indexOf(false), true, "it does not go back and forth in one move");
	assert.equal(slow.quality(false), true);
	assert.equal(slow.ratio(), 2, "the first still frame is whole again");
	assert.equal(slow.quality(true), false, "the next move starts light");
	slow.quality(false);
	slow.wait(30000);
	assert.equal(slow.quality(true), true, "and later it is tried again");
}
console.log("shot camera marker and moving quality PASS");
