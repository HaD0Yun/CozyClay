import assert from "node:assert/strict";
import { boundFraming, presetFraming, shiftRailPatch } from "../src/scene-node/camera-framing.js";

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

console.log("PASS camera framing: shot presets, cam presets, bound framing, and rail shift");
