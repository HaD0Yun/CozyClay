#!/usr/bin/env node
// The USD camera export is checked against a byte snapshot, and its rotation
// is checked a second way with this file's own quaternion maths, so a bug that
// the exporter and its snapshot share still shows up as a wrong look direction.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { serializeUsdCamera } from "../src/usd-camera.js";

const sample = (pos, yaw, pitch, fovDeg, focalMm) => ({ pos, yaw, pitch, fovDeg, focalMm, sensorId: "fullFrame" });
const cameraTrack = Array.from({ length: 12 }, (_, frame) => sample({ x: frame, y: 1.5, z: 4 }, 0, 0, 45, 35));
cameraTrack.push(
	sample({ x: 1, y: 2, z: 3 }, Math.PI / 6, Math.PI / 9, 39.6, 50),
	sample({ x: 1.5, y: 2.25, z: 2.5 }, Math.PI / 4, Math.PI / 12, 31.2, 65),
	sample({ x: 2, y: 2.5, z: 2 }, Math.PI / 2, Math.PI / 9, 24.1, 85),
);
const scene = { frameCount: 15, filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 }, cameraTrack };
const shot = { name: "Arrival", startFrame: 12, endFrame: 14, camera: { mode: "follow" } };

const sceneBefore = JSON.stringify(scene);
const shotBefore = JSON.stringify(shot);
const usda = serializeUsdCamera(scene, shot);

// 1. The whole layer, byte for byte.
const snapshot = readFileSync(new URL("./snapshots/arrival-camera.usda", import.meta.url), "utf8");
assert.equal(usda, snapshot, "the layer matches test/snapshots/arrival-camera.usda");

// 2. The export reads its inputs and changes neither.
assert.equal(JSON.stringify(scene), sceneBefore, "the scene is unchanged");
assert.equal(JSON.stringify(shot), shotBefore, "the shot is unchanged");

// 3. Timing and the gate: a 16:9 crop of full frame keeps the 36 mm width.
for (const text of [
	"timeCodesPerSecond = 24",
	"startTimeCode = 12",
	"endTimeCode = 14",
	"custom float cozyclay:verticalApertureMm = 20.25",
	"custom float cozyclay:horizontalApertureMm = 36",
]) assert.ok(usda.includes(text), `the layer says ${text}`);

// 4. The middle frame comes from its own sample, not from the start frame.
assert.ok(usda.includes("13: (1.5, 2.25, 2.5)"), "frame 13 has its own position");
assert.ok(usda.includes("13: 65,"), "frame 13 has its own focal length");

// 5. Translate, then orient; never an Euler op.
assert.ok(usda.includes('uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:orient"]'), "transform order");
assert.ok(!usda.includes("rotateYXZ"), "no Euler rotate op is written");

// 6. Read the orient samples back as float32 and turn them with independent maths.
function rotate([w, x, y, z], [vx, vy, vz]) {
	// v' = v + 2w (q x v) + 2 q x (q x v), with q the vector part.
	const cx = y * vz - z * vy, cy = z * vx - x * vz, cz = x * vy - y * vx;
	const dx = y * cz - z * cy, dy = z * cx - x * cz, dz = x * cy - y * cx;
	return [vx + 2 * (w * cx + dx), vy + 2 * (w * cy + dy), vz + 2 * (w * cz + dz)];
}
const orientBlock = usda.split("quatf xformOp:orient.timeSamples = {")[1].split("}")[0];
const orientSamples = orientBlock
	.split("\n")
	.map((line) => line.match(/^\s*(\d+): \(([^)]+)\),$/))
	.filter(Boolean)
	.map(([, frame, values]) => ({ frame: Number(frame), quat: values.split(",").map((value) => Math.fround(Number(value))) }));
assert.deepEqual(orientSamples.map((entry) => entry.frame), [12, 13, 14], "one orient sample per frame");
const near = (actual, expected, label) => {
	for (let axis = 0; axis < 3; axis += 1) {
		assert.ok(Math.abs(actual[axis] - expected[axis]) < 1e-6, `${label}: ${actual} vs ${expected}`);
	}
};
for (const { frame, quat } of orientSamples) {
	const { yaw, pitch } = cameraTrack[frame];
	const forward = rotate(quat, [0, 0, -1]);
	near(forward, [-Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), -Math.cos(yaw) * Math.cos(pitch)], `frame ${frame} forward`);
	near(rotate(quat, [0, 1, 0]), [Math.sin(yaw) * Math.sin(pitch), Math.cos(pitch), Math.cos(yaw) * Math.sin(pitch)], `frame ${frame} up`);
	console.log(`frame ${frame} forward (${forward.map((value) => value.toFixed(6)).join(", ")})`);
}

// 7. A shot that runs past the scene's last frame is refused, not padded.
assert.throws(() => serializeUsdCamera(scene, { ...shot, endFrame: 15 }), /outside the scene range/);

console.log("PASS USD camera: 3 frames resolved from their quaternions, 36 x 20.25 mm cropped gate, 24 fps");
