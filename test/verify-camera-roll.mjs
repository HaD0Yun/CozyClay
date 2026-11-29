#!/usr/bin/env node
// Camera roll: a key's framing.rollDeg and a rail block's camera.rollDeg turn
// the shot camera about its lens axis. Level (0) is the default and is left
// out of stored keys and blocks, so older shots stay byte-identical.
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

const near = (actual, expected, tolerance = 1e-9) => Math.abs(actual - expected) <= tolerance;

assert.deepEqual([0, 30, -30, 180, -180, 190, -190, 540].map(cameraRoll), [0, 30, -30, 180, -180, -170, 170, 180], "a roll wraps into -180..180");
assert.deepEqual([undefined, null, "15", NaN, Infinity].map(cameraRoll), [0, 0, 0, 0, 0], "anything but a finite number is level");

const framing = (x, rollDeg) => captureFraming({ pos: { x, y: 1.6, z: 4 }, yaw: 0, pitch: 0, fovDeg: 40, rollDeg });
assert.equal(Object.hasOwn(framing(0, 0), "rollDeg"), false, "a level framing stores no roll");
assert.equal(framing(0, 20).rollDeg, 20, "a framing keeps its roll");
const keyed = { id: "dutch", name: "Dutch", startFrame: 0, endFrame: 24, camera: { mode: "keys" },
	cameraKeys: [{ id: "a", frame: 0, framing: framing(0, 0) }, { id: "b", frame: 24, framing: framing(1, 190) }] };
const stored = createShotAuthoringDocument({ shots: [keyed], frameCount: 48 }).shots[0];
assert.equal(Object.hasOwn(stored.cameraKeys[0].framing, "rollDeg"), false, "a level key stays as it was");
assert.equal(stored.cameraKeys[1].framing.rollDeg, -170, "a stored key's roll is wrapped");
assert.ok(near(interpolateFraming(framing(0, 0), framing(1, 40), { x: 0, z: 0 }, 0.5).rollDeg, 20), "half way eases to half the roll");
assert.equal(Object.hasOwn(interpolateFraming(framing(0, 0), framing(1, 0), { x: 0, z: 0 }, 0.5), "rollDeg"), false, "two level keys ease to a level camera");
const scene = { frameCount: 48, subject: { x: 0, z: 0 }, filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 } };
assert.equal(sampleAt(scene, stored, 24).camera.rollDeg, -170, "the sampled camera carries the key's roll");
assert.equal(Object.hasOwn(sampleAt(scene, stored, 0).camera, "rollDeg"), false, "a level key samples a level camera");
console.log("PASS camera keys carry, wrap and ease a roll; level keys stay as they were");

const railed = updateCameraBlock({ mode: "rail" }, { cameraRail: [{ x: -2, z: 4 }, { x: 2, z: 4 }], rollDeg: 12 });
assert.equal(railed.rollDeg, 12, "a rail block keeps its roll");
assert.equal(Object.hasOwn(updateCameraBlock(railed, { rollDeg: 0 }), "rollDeg"), false, "a level rail stores no roll");
assert.equal(Object.hasOwn(createCameraBlock({ mode: "follow", rollDeg: 12 }), "rollDeg"), false, "no rail, no roll");
const railShot = { id: "rail", name: "Rail", startFrame: 0, endFrame: 23, cameraKeys: [], camera: railed };
const storedRail = createShotAuthoringDocument({ shots: [railShot], frameCount: 24 }).shots[0];
assert.equal(storedRail.camera.rollDeg, 12, "saving the shot keeps the rail's roll");
const subjectTrack = Array.from({ length: 24 }, () => ({ x: 0, y: 0, z: 0 }));
const track = buildShotCameraTracks({ shots: [storedRail], subjectTrack, fps: 24 });
assert.ok(track.every((sample) => sample?.rollDeg === 12), "every rail sample is rolled");
assert.equal(sampleAt({ ...scene, frameCount: 24, cameraTrack: track }, storedRail, 10).camera.rollDeg, 12, "the sampled rail camera is rolled");
console.log("PASS a rail rolls its camera for the whole run and saves the roll with the block");

const keySchema = STUDIO_PATCH_SET_SCHEMAS.shot.properties.cameraKeys;
const key = (framingPatch = {}, extra = {}) => [{ frame: 0, ease: "linear", framing: { pos: { x: 0, y: 1.6, z: 4 }, yaw: 0, pitch: 0, fovDeg: 40, ...framingPatch }, ...extra }];
validateStudioSchema(keySchema, key());
assert.throws(() => validateStudioSchema(keySchema, key({}, { ease: "invalid" })), "an unknown ease is refused");
validateStudioSchema(keySchema, key({ rollDeg: 15 }));
assert.throws(() => validateStudioSchema(keySchema, key({ rollDeg: 400 })), "a key roll past 180 is refused");
const railInput = studioActionDeclaration("shot.setCameraRail").input;
const railArgs = (rollDeg) => ({ shotId: "rail", points: [{ x: 0, z: 0 }, { x: 1, z: 0 }], rollDeg });
validateStudioSchema(railInput, railArgs(-15));
assert.throws(() => validateStudioSchema(railInput, railArgs(200)), /rollDeg|180/, "a rail roll past 180 is refused");
console.log("PASS shot.cameraKeys and shot.setCameraRail take a roll in degrees");

const sample = { pos: { x: 1, y: 2, z: 3 }, yaw: Math.PI / 6, pitch: Math.PI / 9, rollDeg: 25, fovDeg: 40, focalMm: 50, sensorId: "fullFrame" };
const usda = serializeUsdCamera({ frameCount: 1, cameraTrack: [sample], filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 } },
	{ name: "Dutch", startFrame: 0, endFrame: 0, camera: { mode: "follow" } });
const match = usda.match(/quatf xformOp:orient = \(([^,()]+),([^,()]+),([^,()]+),([^,()]+)\)/);
assert.ok(match, "the USD camera has an orientation");
const [w, x, y, z] = match.slice(1).map(Number);
const expected = new THREE.Quaternion().setFromEuler(new THREE.Euler(sample.pitch, sample.yaw, THREE.MathUtils.degToRad(sample.rollDeg), "YXZ"));
const shown = `USD (${w}, ${x}, ${y}, ${z}) vs three (${expected.w}, ${expected.x}, ${expected.y}, ${expected.z})`;
assert.ok(near(w, expected.w, 1e-6) && near(x, expected.x, 1e-6) && near(y, expected.y, 1e-6) && near(z, expected.z, 1e-6), shown);
console.log("PASS the USD camera's orientation includes the roll");
