// Keep the browser's editable records and rig reads in step with the published WASM.
import assert from "node:assert/strict";
import { createSceneObject, normalizeSceneObject, updateSceneObject, objectMaterialKeys } from "../../src/kernel/doc-store.js";
import { objectGraspFields, objectGraspPatch } from "../../src/object-grasp.js";
import { objectLookFields, objectLookPatch, lightLibraryEntry } from "../../src/object-look.js";
import { EFFECT_ENTRY, effectFields } from "../../src/effects/effect-record.js";
import { TEXT_ENTRY, textPatch } from "../../src/text/text-record.js";
import { applyPlanView } from "../../src/kernel/camera-kernel.js";
import { samplePlacement } from "../../src/kernel/motion-kernel.js";
import * as rig from "../../src/kernel/rig-kernel.js";
import { normalizeBoneName } from "../../src/poses.js";
import { MIDDLE_BIND, TRACK_RIG, turnOnBone } from "../../src/kernel/lowvis-kernel.js";
import { persistentRender } from "../bus/persistent-hooks.mjs";
import { useEditorGlide } from "../../src/use-editor-glide.js";

function patchMatches(object, patch, edits) {
	const [updated] = updateSceneObject([object], object.id, patch);
	assert.ok(Object.keys(edits).length);
	for (const [name, value] of Object.entries(edits)) assert.deepEqual(updated[name] ?? null, value, name);
}

const light = createSceneObject("point-light");
assert.equal(light.renderer, "light");
assert.deepEqual(objectLookFields(light, lightLibraryEntry("point-light")).light, light.light);
const dim = { light: { intensity: 0.5 } };
patchMatches(light, dim, objectLookPatch(light, dim));
const prop = createSceneObject("cube");
assert.deepEqual(objectMaterialKeys(prop.renderer), ["material", "finish"]);
const socket = { grasp: { handle: { at: [0.1, 0.5, 0.2], axis: [0, 2, 0] } } };
const withSocket = normalizeSceneObject({ ...prop, ...socket });
assert.deepEqual(withSocket.grasp, objectGraspFields(socket).grasp);
patchMatches(withSocket, { grasp: null }, objectGraspPatch(withSocket, { grasp: null }));
const text = createSceneObject(TEXT_ENTRY.kind);
const caption = { text: { value: "한글" } };
patchMatches(text, caption, textPatch(text, caption));
const effect = createSceneObject(EFFECT_ENTRY.kind);
assert.deepEqual(effectFields(effect).effect, effect.effect);
assert.deepEqual(effectFields(prop), {});
console.log("PASS the kernel and editor agree on light, socket, caption and effect records");

const sk = rig.skeletonFor(TRACK_RIG);
const file = rig.rigFile(TRACK_RIG);
const locals = file.bones.map(bone => bone.localQuat), hips = sk.restLocalPos[sk.index.Hips];
const full = rig.fk(sk, locals, hips);
const points = rig.fkPoints(sk, locals, hips);
assert.deepEqual(points.P, full.P, "packed playback and a full skeleton read must agree");
assert.ok(rig.rigKernelState().kernel);
assert.equal(rig.retargetFrame(TRACK_RIG, locals, hips), null, "a shipped skeleton needs no retarget map");
for (const side of ["Left", "Right"]) {
	const finger = sk.index[side + "HandMiddle1"];
	assert.ok(MIDDLE_BIND[side].every((q, i) => Math.abs(q - locals[finger][i]) < 1e-6));
}
const character = { id: "a", pos: Array.from({ length: 17 }, (_, i) => [0.01 * i, 1, 0]).flat(), quat: Array.from({ length: 17 }, () => [0, 0, 0, 1]).flat() };
const turn = turnOnBone(character, "rightHand", [0, 0, 0, 1]);
assert.ok(Math.abs(Math.hypot(...turn) - 1) < 1e-6);
const imported = rig.registerRig("test-imported", file);
assert.deepEqual(imported.names, sk.names);
assert.throws(() => rig.registerRig(TRACK_RIG, file));
const nodes = [{ name: "mixamorig:Hips", children: [1] }, { name: "Head", translation: [0, 1, 0] }];
const { raw } = rig.readGltfSkeleton({ asset: { version: "2.0" }, nodes, skins: [{ joints: [0, 1] }] });
assert.equal(normalizeBoneName(raw.bones[0].name), "mixamorighips");
assert.equal(raw.bones[1].parent, 0);
assert.deepEqual(raw.bones[1].localPos, [0, 1, 0]);
console.log("PASS a registered rig, glTF skeleton, attachment and packed joint positions");

const trimmed = rig.trimTakeEdit(rig.createTakeEdit(30), 3, 26);
assert.deepEqual(rig.normalizeTakeEdit(trimmed, 30), trimmed);
const patch = rig.sourcePatch({ start: 0, end: 1, bones: ["Hips"], rot: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1]) }, trimmed, 30);
assert.deepEqual(patch.frames, [3, 4]);
assert.deepEqual(rig.normalizeBaked([patch]), [patch]);
assert.deepEqual(samplePlacement([{ frame: 0, x: 1, z: 2, rot: 170 }, { frame: 60, x: 5, z: 0, rot: -170 }], 30), { x: 3, z: 1, rot: 180 });
const plan = { position: {}, updateProjectionMatrix() {}, updateMatrixWorld() {} };
applyPlanView(plan, { x: 1, z: 3, zoom: 2 }, 1.5);
assert.deepEqual(plan.position, { x: 1, z: 3 });
assert.equal((plan.right - plan.left) / (plan.top - plan.bottom), 1.5);
console.log("PASS a trimmed take maps edits to the source and a plan view keeps its aspect");

const callbacks = new Map();
let next = 0;
globalThis.window = new EventTarget();
globalThis.requestAnimationFrame = fn => { callbacks.set(++next, fn); return next; };
globalThis.cancelAnimationFrame = id => callbacks.delete(id);
const eye = { position: { x: 1, y: 2, z: 3 }, rotation: { x: 0, y: 0 } };
globalThis.__cozyclayKernelView = { camera: () => eye, lockState: () => ({ held: false }) };
const render = persistentRender(useEditorGlide);
for (const event of ["pointerdown", "wheel", "keydown", "blur"]) {
	render()({ position: { x: 3, y: 2, z: 1 }, target: { x: 0, y: 1, z: 0 } });
	assert.equal(callbacks.size, 1);
	render();
	window.dispatchEvent(new Event(event));
	assert.equal(callbacks.size, 0, event + " cancels framing across a re-render");
}
console.log("PASS active input immediately takes over from a framing command");
