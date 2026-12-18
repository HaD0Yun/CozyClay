// Keep the browser's editable records and rig reads in step with the published WASM.
import assert from "node:assert/strict";
import { createSceneObject, normalizeSceneObject, updateSceneObject, objectMaterialKeys } from "../../src/kernel/doc-store.js";
import { objectGraspFields, objectGraspPatch } from "../../src/object-grasp.js";
import { objectLookFields, objectLookPatch, lightLibraryEntry } from "../../src/object-look.js";
import { EFFECT_ENTRY, effectFields } from "../../src/effects/effect-record.js";
import { TEXT_ENTRY, textPatch } from "../../src/text/text-record.js";
import { applyPlanView } from "../../src/kernel/camera-kernel.js";
import { normalizeTakeSource, samplePlacement, savedTakeSource } from "../../src/kernel/motion-kernel.js";
import { readCastTakes } from "../../src/kernel/cast-kernel.js";
import { loadViewWasm } from "../../src/kernel/view-wasm.js";
import { install as bindPanels } from "../../src/kernel/bind/panels.js";
import { measureKernel } from "../../src/kernel/measure-kernel.js";
import { fitHeld, heldIssues } from "../../src/kernel/motion-held.js";
import { solidsOf } from "../../src/kernel/solid-kernel.js";
import { previewPixels, withPreview } from "../../src/kernel/preview.js";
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

// Compare the small requests with the unabridged kernel contract. A timing
// edit, new recording or invalid source must be visible on the very next read.
{
	const kernel = await loadViewWasm();
	const raw = { frames: 240, rot: Buffer.alloc(240 * 65 * 16).toString("base64"), hips: Buffer.alloc(240 * 12).toString("base64"), objects: {} };
	const spec = { schema: "cozyclay.motion-spec.v1", frames: 240, raw };
	const source = { schema: "cozyclay.take.v3", rig: TRACK_RIG, spec, placement: { position: [1, 0, -1], yaw: 15 }, scene: { objects: {} } };
	const descriptor = { source, studioTakeId: "one", edit: rig.createTakeEdit(240) };
	const saved = savedTakeSource(descriptor);
	assert.equal(JSON.stringify(saved), JSON.stringify(kernel.view("motion.takeSource.saved", { descriptor })));
	assert.deepEqual(normalizeTakeSource(saved), kernel.view("motion.takeSource.normalize", { value: saved }));
	assert.equal(normalizeTakeSource({ ...saved, placement: null }), null);
	saved.spec.raw.objects.cup = {};
	assert.deepEqual(raw.objects, {});
	raw.hips = Buffer.alloc(240 * 12, 1).toString("base64");
	assert.equal(savedTakeSource(descriptor).spec.raw.hips, raw.hips);
	const document = { characters: [{ id: "a", motionTake: saved }, { id: "b", motionTake: saved }],
		motion: [{ id: "a", take: null }, { id: "a", take: descriptor, fullTake: descriptor }] };
	const characters = kernel.view("cast.withLiveTakes", document);
	for (const named of [[], ["a"], ["b", "a"]]) {
		const current = readCastTakes(document.characters, id => named.includes(id), document);
		assert.deepEqual(current, kernel.view("cast.readCastTakes", { characters, named }));
		assert.equal(current[1].motionTake, null);
	}
	assert.deepEqual(readCastTakes(document.characters, () => false), kernel.view("cast.readCastTakes", { characters: document.characters, named: [] }));
	assert.equal(document.characters[1].motionTake, saved);
}
console.log("PASS take metadata reads preserve encoded tracks, edits and the current layer");

// A bounds query may carry a proposed placement different from the mounted
// character. The session already has its rig and take, even for a draft.
{
	const placement = { id: "a", model: TRACK_RIG, x: -1, y: 0.2, z: 3, rot: 45, scale: 1.2 };
	const entity = { ...placement, motionTake: { hips: new Float32Array(720) }, adaptedRig: file };
	const kernel = { view: (method, params) => JSON.parse(JSON.stringify({ method, params })) };
	const previous = globalThis.__cozyclayKernelView;
	globalThis.__cozyclayKernelView = { name: "test", info: () => ({ opened: true }), kernel };
	try {
		const query = measureKernel("measure.bounds", { entity, frame: 173, look: "block" });
		assert.deepEqual(query, { method: "measure.bounds", params: { view: "test", entity: placement, frame: 173, look: "block" } });
		assert.equal(entity.motionTake.hips.length, 720);
	} finally {
		globalThis.__cozyclayKernelView = previous;
	}
}

// Use the callback path as a reference, including a transparent body. A
// record-backed camera must never make a per-ray trip through the page.
{
	const ball = { pos: [0, 0, 2], R: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], half: [1, 1, 1] };
	const out = { data: { model: TRACK_RIG, f0: 0, frames: [[[0, 0.2, 0], [0, 1, 0], [0, 1.6, 0]]], boxes: [{ ball }] } };
	const cam = { eye: [0, 1, 5], lookAt: [0, 1, 0] };
	const opts = { asked: 0, tanV: 0.4, aspect: 1.5, fraction: 0.8, levelShare: 0.5 };
	const answers = options => [fitHeld(out, [0], options), heldIssues(out, cam, [0], options)];
	const questions = () => globalThis.__cozyclaySolidKernel?.questions ?? 0;
	for (const material of ["clay", "glass"]) {
		const records = [{ renderer: "sphere", id: "ball", height: 2, footprint: { width: 2, depth: 2 }, material }];
		const before = questions();
		const direct = answers({ ...opts, records });
		assert.equal(questions(), before);
		assert.deepEqual(direct, answers({ ...opts, solids: solidsOf(records) }));
		assert.ok(questions() > before);
	}
}
console.log("PASS recorded solids and custom sight lines agree on a held camera");

// Independent sheet handles live until the asynchronous callback settles.
// A failed sheet must free its slot and an empty GPU read must retry once.
{
	const doc = { scenes: [] };
	await assert.rejects(withPreview(doc, async (_, first) => {
		await withPreview(doc, async (module, second) => {
			assert.notEqual(first, second);
			const fresh = module.export_open("{}");
			assert.notEqual(first, fresh);
			module.export_close(fresh);
		});
		throw new Error("sheet interrupted");
	}), /sheet interrupted/);
	await withPreview(doc, (_, id) => assert.equal(id, 0));
	const counts = { redrawn: 0 }, calls = [];
	const module = { export_reset: () => calls.push("reset"), export_start: async () => calls.push("start") };
	const pixel = new Uint8Array([1, 2, 3, 255]);
	const draw = async () => calls.length ? pixel : new Uint8Array(4);
	assert.equal(await previewPixels(module, draw, counts), pixel);
	assert.equal(counts.redrawn, 1);
	assert.deepEqual(calls, ["reset", "start"]);
	await assert.rejects(previewPixels(module, async () => new Uint8Array(4), counts), /empty frame/);
	assert.equal(counts.redrawn, 2);
}
console.log("PASS a failed sheet releases its document and retries an empty preview once");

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

// Motion and shot measures use the viewport document before the agent closes
// its single undo entry. A cancelled turn must also clear the preview.
{
	const writes = new Map(), calls = [];
	let active = true, gesture = false, onEvent, onSettle, scene = { id: "scene", take: 0 };
	const appContext = {
		storeDomain: key => ({ documentStore: { subscribe(fn) { writes.set(key, fn); return () => writes.delete(key); } } }),
		composing: () => active,
		bus: { uiGesture: () => gesture, subscribe: fn => { onEvent = fn; } },
		onDocumentSettled: fn => { onSettle = fn; },
	};
	const tick = () => new Promise(resolve => setImmediate(resolve));
	const project = globalThis.__cozyclayProject;
	globalThis.__cozyclayProject = { document: () => ({ scenes: { activeSceneId: scene.id, scenes: [scene] } }) };
	const stop = bindPanels({ appContext, page: { read: () => ({ scene }) },
		call: async (method, { doc, preview }) => { calls.push([method, doc.scene.take, preview]); return { state: {} }; } });
	try {
		writes.get("cast")();
		scene = { ...scene, take: 1 };
		writes.get("motion")();
		await tick();
		assert.deepEqual(calls, [["view.doc", 1, true]], "one preview, even without a display frame");
		writes.get("shot")();
		await tick();
		assert.equal(calls.length, 2);
		active = false;
		scene = { ...scene, take: 0 };
		onEvent({ type: "agent.turn.closed" });
		await tick();
		assert.deepEqual(calls.pop(), ["view.commit", 0, undefined], "cancel restores the original scene");
		active = true;
		scene = { ...scene, take: 2 };
		writes.get("motion")();
		active = false;
		onSettle("commit");
		onEvent({ type: "agent.turn.closed" });
		await tick();
		assert.deepEqual(calls.slice(2), [["view.commit", 2, undefined]], "settled writes never get a late preview");
		active = gesture = true;
		writes.get("objects")();
		writes.get("objects")();
		assert.equal(callbacks.size, 1);
		active = false;
		onEvent({ type: "gesture.ended" });
		assert.equal(callbacks.size, 0);
	} finally {
		stop();
		if (project === undefined) delete globalThis.__cozyclayProject;
		else globalThis.__cozyclayProject = project;
	}
	assert.equal(writes.size, 0);
}
console.log("PASS a composed turn previews the current scene and settles exactly once");
