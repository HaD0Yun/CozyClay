import assert from "node:assert/strict";
import { boundFraming, boundOfScene, presetFraming, shiftRailPatch } from "../src/scene-node/camera-framing.js";

const filmback = { sensorId: "fullFrame", aspectRatio: 16 / 9 };
const origin = { x: 0, y: 0, z: 0, height: 1.8 };

const closeup = presetFraming("closeup", origin, filmback);
assert.equal(closeup.presetKey, "closeup");
assert.equal(closeup.cameraPresetId, null);
assert.equal(closeup.fovDeg, 45);
assert.ok(closeup.pos.z > 0.5 && closeup.pos.z < 2);

const loco = presetFraming("mocapLocomotion", origin, filmback);
assert.equal(loco.cameraPresetId, "mocapLocomotion");
assert.equal(loco.presetKey, null);
assert.ok(loco.fovDeg > 14 && loco.fovDeg < 16, `expected ~14.4 deg for 80mm, got ${loco.fovDeg}`);
assert.ok(loco.pos.x > 5 && loco.pos.z > 5);
assert.equal(presetFraming("nonexistent", origin, filmback), null);

const far = boundFraming({ x: 6, y: 1, z: -4 }, 1.2, 40, "medium");
assert.ok(far.pos.x > 6 && far.pos.z < 2);

const moved = shiftRailPatch(
	{ cameraRail: [{ x: 0, z: 6 }, { x: 0, z: 4 }], craneHeight: { points: [{ t: 0, height: 1.5 }, { t: 1, height: 1.5 }] } },
	{ x: 0.8, y: -2, z: -0.5 },
	false,
	{ head: null, camera: { yaw: 0, pitch: 0 } },
	{ yaw: 0, pitch: 0 },
);
assert.deepEqual(moved.cameraRail, [{ x: 0.8, z: 5.5 }, { x: 0.8, z: 3.5 }]);
assert.deepEqual(moved.craneHeight.points.map((p) => p.height), [0.1, 0.1]);
assert.equal("head" in moved, false);

// A preset on a picked thing aims at it, from outside it whatever its size.
for (const [height, y] of [[0.5, 1.2], [5, 2.5]]) for (const key of ["closeup", "medium", "wide", "low", "high"]) {
	const { pos } = presetFraming(key, { x: 3, y, z: 1.6, height, fromObject: true }, filmback);
	assert.ok(Math.hypot(pos.x - 3, pos.y - y, pos.z - 1.6) > height / 2, `${key} of a ${height} m thing stands outside it`);
}

// Framing the whole scene leaves out the widest thing only when the eye cannot stand back far enough to see it all.
const things = [{ x: 0, y: 1, z: 0, radius: 1 }, { x: 6, y: 1, z: 0, radius: 1 }], lawn = { x: -20, y: 0, z: -30, radius: 62 }, near = radius => radius <= 30;
assert.deepEqual(boundOfScene([lawn, ...things], near), { target: { x: 3, y: 1, z: 0 }, radius: 4 });
assert.ok(boundOfScene([lawn, ...things], () => true).radius > 62);
assert.equal(boundOfScene([lawn], near).radius, 62, "a scene of one wide thing keeps it");
assert.equal(boundOfScene([], near), null);
console.log("PASS camera framing: shot presets, cam presets, bound framing, and rail shift");
