// Camera roll: a key's framing.rollDeg and a rail block's camera.rollDeg turn
// the shot camera about its lens axis. Level is the default and is never
// written, so shots stored before roll existed stay byte-identical.
import assert from "node:assert/strict";
import * as THREE from "three";
import { cameraRoll, createCameraBlock, updateCameraBlock } from "../src/camera-block.js";
import { buildShotCameraTracks } from "../src/camera-direction.js";
import { captureFraming, interpolateFraming } from "../src/camera-move.js";
import { sampleAt } from "../src/sample-at.js";
import { createShotAuthoringDocument } from "../src/shot-authoring.js";
import { studioActionDeclaration } from "../src/studio-actions.js";
import { STUDIO_PATCH_SET_SCHEMAS, validateStudioSchema } from "../src/studio-agent-protocol.js";
import { serializeUsdCamera } from "../src/usd-camera.js";

const near = (actual, expected, eps = 1e-9) => Math.abs(actual - expected) <= eps;
const filmback = { sensorId: "fullFrame", aspectRatio: 16 / 9 };
const origin = { x: 0, z: 0 };
const framingAt = (x, rollDeg = 0) => captureFraming({ pos: { x, y: 1.6, z: 4 }, yaw: 0, pitch: 0, fovDeg: 40, rollDeg });

// Roll values and keys.
{
	const wraps = [[0, 0], [30, 30], [-30, -30], [180, 180], [-180, -180], [190, -170], [-190, 170], [540, 180]];
	for (const [input, expected] of wraps) assert.equal(cameraRoll(input), expected, `cameraRoll(${input}) wraps to ${expected}`);
	for (const input of [undefined, null, "15", NaN, Infinity]) assert.equal(cameraRoll(input), 0, `cameraRoll(${String(input)}) is level`);

	assert.equal(Object.hasOwn(framingAt(0), "rollDeg"), false, "a level framing carries no rollDeg");
	assert.equal(framingAt(0, 20).rollDeg, 20, "a rolled framing keeps its rollDeg");

	const keyed = {
		id: "dutch", startFrame: 0, endFrame: 24, camera: { mode: "keys" },
		cameraKeys: [{ frame: 0, framing: framingAt(0) }, { frame: 24, framing: framingAt(1, 190) }],
	};
	const [stored] = createShotAuthoringDocument({ shots: [keyed], frameCount: 48 }).shots;
	assert.equal(Object.hasOwn(stored.cameraKeys[0].framing, "rollDeg"), false, "a stored level key gains no rollDeg");
	assert.equal(stored.cameraKeys[1].framing.rollDeg, -170, "a stored key's roll wraps to -170");

	const half = interpolateFraming(framingAt(0), framingAt(0, 40), origin, 0.5);
	assert.ok(near(half.rollDeg, 20), `half way to roll 40 eases to 20 (got ${half.rollDeg})`);
	assert.equal(Object.hasOwn(interpolateFraming(framingAt(0), framingAt(1), origin, 0.5), "rollDeg"), false, "easing between level framings stays level");

	const scene = { frameCount: 48, subject: { x: 0, z: 0 }, filmback };
	assert.equal(sampleAt(scene, stored, 24).camera.rollDeg, -170, "the sampled key camera rolls -170 at frame 24");
	assert.equal(Object.hasOwn(sampleAt(scene, stored, 0).camera, "rollDeg"), false, "the sampled level key has no rollDeg");
	console.log("PASS camera keys carry, wrap and ease a roll; level keys stay as they were");
}

// Rails.
{
	const railed = updateCameraBlock({ mode: "rail" }, { cameraRail: [{ x: -2, z: 4 }, { x: 2, z: 4 }], rollDeg: 12 });
	assert.equal(railed.rollDeg, 12, "a rail block keeps its roll");
	assert.equal(Object.hasOwn(updateCameraBlock(railed, { rollDeg: 0 }), "rollDeg"), false, "a level rail drops the field");
	assert.equal(Object.hasOwn(createCameraBlock({ mode: "follow", rollDeg: 12 }), "rollDeg"), false, "no rail, no roll");

	const shot = { id: "rail", startFrame: 0, endFrame: 23, cameraKeys: [], camera: railed };
	const [stored] = createShotAuthoringDocument({ shots: [shot], frameCount: 24 }).shots;
	assert.equal(stored.camera.rollDeg, 12, "the stored rail block keeps rollDeg 12");

	const subjectTrack = Array.from({ length: 24 }, () => ({ x: 0, z: 0 }));
	const track = buildShotCameraTracks({ shots: [stored], subjectTrack, fps: 24 });
	assert.ok(track.length > 0, "the rail builds a track");
	track.forEach((sample, frame) => assert.equal(sample?.rollDeg, 12, `the rail camera rolls 12 at frame ${frame}`));
	const sampled = sampleAt({ frameCount: 24, cameraTrack: track }, stored, 10).camera;
	assert.equal(sampled.rollDeg, 12, "the sampled rail camera rolls 12");
	console.log("PASS a rail rolls its camera for the whole run and saves the roll with the block");
}

// Agent schemas.
{
	const keysSchema = STUDIO_PATCH_SET_SCHEMAS.shot.properties.cameraKeys;
	const key = (ease, rollDeg) => [{ frame: 0, ease, framing: { pos: { x: 0, y: 1.6, z: 4 }, yaw: 0, pitch: 0, fovDeg: 40, ...(rollDeg === undefined ? {} : { rollDeg }) } }];
	assert.doesNotThrow(() => validateStudioSchema(keysSchema, key("linear")), "cameraKeys accepts a linear key");
	assert.throws(() => validateStudioSchema(keysSchema, key("invalid")), "cameraKeys refuses an unknown ease");
	assert.doesNotThrow(() => validateStudioSchema(keysSchema, key("linear", 15)), "cameraKeys accepts roll 15");
	assert.throws(() => validateStudioSchema(keysSchema, key("linear", 400)), "cameraKeys refuses roll 400");

	const railSchema = studioActionDeclaration("shot.setCameraRail").input;
	const rail = (rollDeg) => ({ shotId: "rail", points: [{ x: 0, z: 0 }, { x: 1, z: 0 }], rollDeg });
	assert.doesNotThrow(() => validateStudioSchema(railSchema, rail(-15)), "setCameraRail accepts roll -15");
	assert.throws(() => validateStudioSchema(railSchema, rail(200)), (error) => /rollDeg|180/.test(String(error?.message)), "setCameraRail refuses roll 200 and names the limit");
	console.log("PASS shot.cameraKeys and shot.setCameraRail take a roll in degrees");
}

// USD.
{
	const yaw = Math.PI / 6, pitch = Math.PI / 9, rollDeg = 25;
	const sample = { pos: { x: 1, y: 2, z: 3 }, yaw, pitch, rollDeg, fovDeg: 40, focalMm: 50, sensor: "fullFrame" };
	const scene = { frameCount: 1, filmback, cameraTrack: [sample] };
	const usda = serializeUsdCamera(scene, { id: "dutch", name: "Dutch", startFrame: 0, endFrame: 0, cameraKeys: [], camera: { mode: "follow" } });
	const match = usda.match(/quatf xformOp:orient = \(([^)]*)\)/);
	assert.ok(match, "the USDA text has an orient value");
	const written = match[1].split(",").map(Number);
	assert.equal(written.length, 4, "the orient value has four numbers");
	const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, rollDeg * Math.PI / 180, "YXZ"));
	const expected = [q.w, q.x, q.y, q.z];
	assert.ok(written.every((value, i) => near(value, expected[i], 1e-6)), `orient ${JSON.stringify(written)} matches ${JSON.stringify(expected)}`);
	console.log("PASS the USD camera's orientation includes the roll");
}
