#!/usr/bin/env node
// USD camera export: one shot becomes one animated UsdGeomCamera whose text
// matches the kept snapshot, sampled per frame, with orientation as a quatf.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { serializeUsdCamera } from "../src/usd-camera.js";

const snapshotUrl = new URL("./snapshots/arrival-camera.usda", import.meta.url);

const cameraTrack = [];
for (let frame = 0; frame < 12; frame += 1) {
	cameraTrack.push({
		pos: { x: frame, y: 1.5, z: 4 },
		yaw: 0,
		pitch: 0,
		fovDeg: 45,
		focalMm: 35,
		sensorId: "fullFrame",
	});
}
cameraTrack.push(
	{ pos: { x: 1, y: 2, z: 3 }, yaw: Math.PI / 6, pitch: Math.PI / 9, fovDeg: 39.6, focalMm: 50, sensorId: "fullFrame" },
	{ pos: { x: 1.5, y: 2.25, z: 2.5 }, yaw: Math.PI / 4, pitch: Math.PI / 12, fovDeg: 31.2, focalMm: 65, sensorId: "fullFrame" },
	{ pos: { x: 2, y: 2.5, z: 2 }, yaw: Math.PI / 2, pitch: Math.PI / 9, fovDeg: 24.1, focalMm: 85, sensorId: "fullFrame" },
);

const scene = {
	frameCount: 15,
	cameraTrack,
	filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 },
};
const shot = { name: "Arrival", startFrame: 12, endFrame: 14, camera: { mode: "follow" } };

// 1. Snapshot.
const before = JSON.stringify({ scene, shot });
const usda = serializeUsdCamera(scene, shot);
const snapshot = await readFile(snapshotUrl, "utf8");
assert.equal(usda, snapshot, "USDA output must match test/snapshots/arrival-camera.usda");

// 2. Purity.
assert.equal(JSON.stringify({ scene, shot }), before, "serializeUsdCamera must not change the scene or the shot");

// 3. Layer metadata and gate.
assert.ok(usda.includes("timeCodesPerSecond = 24"), "time codes run at the 24 fps timeline rate");
assert.ok(usda.includes("startTimeCode = 12"), "start time code is the shot start");
assert.ok(usda.includes("endTimeCode = 14"), "end time code is the shot end");
assert.ok(usda.includes("custom float cozyclay:verticalApertureMm = 20.25"), "vertical gate is the cropped 20.25 mm");
assert.ok(
	usda.includes("custom float cozyclay:horizontalApertureMm = 36"),
	"a 16:9 crop restores the 36 mm horizontal gate, not the 20.25 mm vertical one",
);

// 4. Per-frame sampling.
assert.ok(
	usda.includes("13: (1.5, 2.25, 2.5)"),
	"the middle frame comes from per-frame sampling, not the start-frame metadata camera",
);
assert.ok(usda.includes("13: 65,"), "focal length is animated from the same per-frame sample");

// 5. Transform ops.
assert.ok(
	usda.includes('uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:orient"]'),
	"transform order is translate then orient",
);
assert.ok(!usda.includes("rotateYXZ"), "no Euler op is written");

// 6. Orientation, resolved without the exporter.
const orientBlock = usda.split("quatf xformOp:orient.timeSamples = {\n")[1]?.split("\n    }")[0];
assert.ok(orientBlock, "the orient time samples block exists");
const orientByFrame = new Map();
for (const line of orientBlock.split("\n")) {
	const match = line.match(/^\s*(\d+):\s*\(([^)]*)\),\s*$/);
	if (!match) continue;
	orientByFrame.set(Number(match[1]), match[2].split(",").map((part) => Math.fround(Number(part))));
}
assert.equal(orientByFrame.size, 3, "one orient sample per shot frame");

function rotate([w, x, y, z], [vx, vy, vz]) {
	// t = 2 * (q.xyz x v); v' = v + w * t + q.xyz x t
	const tx = 2 * (y * vz - z * vy);
	const ty = 2 * (z * vx - x * vz);
	const tz = 2 * (x * vy - y * vx);
	return [
		vx + w * tx + (y * tz - z * ty),
		vy + w * ty + (z * tx - x * tz),
		vz + w * tz + (x * ty - y * tx),
	];
}

function assertVector(frame, name, actual, expected) {
	["x", "y", "z"].forEach((axis, index) => {
		assert.ok(
			Math.abs(actual[index] - expected[index]) <= 1e-6,
			`frame ${frame} ${name}.${axis}: got ${actual[index]}, expected ${expected[index]}`,
		);
	});
}

for (const frame of [12, 13, 14]) {
	const quaternion = orientByFrame.get(frame);
	assert.ok(quaternion, `orient sample for frame ${frame} exists`);
	const { yaw, pitch } = cameraTrack[frame];
	const forward = rotate(quaternion, [0, 0, -1]);
	const up = rotate(quaternion, [0, 1, 0]);
	assertVector(frame, "forward", forward, [
		-Math.sin(yaw) * Math.cos(pitch),
		Math.sin(pitch),
		-Math.cos(yaw) * Math.cos(pitch),
	]);
	assertVector(frame, "up", up, [
		Math.sin(yaw) * Math.sin(pitch),
		Math.cos(pitch),
		Math.cos(yaw) * Math.sin(pitch),
	]);
	console.log(`frame ${frame} forward (${forward.map((value) => value.toFixed(10)).join(", ")})`);
}

// 7. A clamped sample must not duplicate the last frame.
assert.throws(
	() => serializeUsdCamera(scene, { ...shot, endFrame: 15 }),
	/outside the scene range/,
	"frame 15 is past the 15-frame scene",
);

console.log("USD camera verified: 3 quaternion-resolved frames, 36 x 20.25 mm cropped gate, 24 fps.");
