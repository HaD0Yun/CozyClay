#!/usr/bin/env node
// The studio side of a character imported with a skeleton of its own (character-import.js, character-rig.js),
// without a browser: the ue5 file built from the X Bot bind
// (fixtures/ue5-character-glb.mjs) read by the kernel's model reader (kernel/model-file-kernel.js), as the import reads it.
//   (a) adaptCharacterScene reads and adapts it: detected ue5, cm, a per-file model id; files the player could not
//       drive are refused (no bones, two bones of one name, a non-bone node between two bones, a scaled joint).
//   (b) the project file keeps it: createCharacterEntry keeps the model, the rig and the report; an entry missing a
//       part falls back to the default body; the file's asset stays reachable (referencedAssetIds).
//   (c) two actors can share one file while a raw take animates only one of them.
//   (d) a malformed entry (a project file, load_scenes, an agent patch): a report without Hips, a bone without its
//       localQuat, a rig without landmarks is dropped to the default body, registers nothing, and builds and plays
//       nothing without throwing; the compile path registers the cast through registerCastRigs.
//   (e) the Add menu's import reads the skeleton before it opens the asset store: a refused file is never stored.
import "./lowvis/block-figure.mjs"; // the rig's own body: scale 1 of the block figure (figure.js: the launch names the look)
import { loadViewWasm } from "../src/kernel/view-wasm.js";
import { encodeRawTrack } from "../src/kernel/raw-track.js";
import { modelNodes } from "../src/kernel/model-file-kernel.js";
import { buildUe5Glb } from "./fixtures/ue5-character-glb.mjs";
import { adaptCharacterScene, addImportedCharacter } from "../src/character-import.js";
import { registerCastRigs, isImportedCharacter, importedRigData } from "../src/character-rig.js";
import { createCharacterEntry } from "../src/scenes.js";
import { referencedAssetIds } from "../src/scene-assets.js";
import { skeletonFor } from "../src/kernel/rig-kernel.js";
import { createStudioAppActions } from "../src/commands/index.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const refusal = fn => { try { fn(); return null; } catch (error) { return error.message; } };
const parse = async bytes => modelNodes("model/gltf-binary", bytes);
/** `nodes` with `node` put into the walk at `at`, under `parent`, and the node that was at `at` moved under it. */
const insertAbove = (nodes, at, node, parent = nodes[at].parent) => {
	const out = nodes.map(n => ({ ...n, parent: n.parent >= at ? n.parent + 1 : n.parent }));
	out.splice(at, 0, { position: [0, 0, 0], quaternion: [0, 0, 0, 1], scale: [1, 1, 1], ...node, parent });
	out[at + 1].parent = at;
	return out;
};
const named = (nodes, name) => nodes.findIndex(n => n.name === name);

// --- (a) read and adapt -----------------------------------------------------------------------------------------------
const { bytes, names } = buildUe5Glb(), source = await parse(bytes), assetId = `mesh-${"ab".repeat(16)}`;
const fields = adaptCharacterScene(source, { assetId, name: "ue5-xbot" });
const { report, raw, sources } = fields.rigImport;
expect("detects the ue5 names", report.detected.id === "ue5" && report.template === "ue5", JSON.stringify(report.detected));
expect("reads centimetres", raw.units === "cm" && fields.rigImport.unitsDetected === true, raw.units);
expect("model id per file and template", fields.model === `rig-${"ab".repeat(8)}-auto`, fields.model);
expect("maps Hips to the file's pelvis", report.retarget.Hips.source === names.Hips && sources.includes(names.Hips), report.retarget.Hips.source);
const forced = adaptCharacterScene(source, { assetId, template: "ue5" });
expect("a forced template gets its own model id", forced.model === `rig-${"ab".repeat(8)}-ue5` && forced.rigImport.template === "ue5", forced.model);
const lone = [{ name: "", parent: -1, position: [0, 0, 0], quaternion: [0, 0, 0, 1], scale: [1, 1, 1], bone: false }];
expect("a file without bones is refused", /no skeleton/.test(refusal(() => adaptCharacterScene(lone, { assetId })) ?? ""));
const twin = await parse(bytes);
twin[named(twin, names.LeftHand)].name = names.RightHand;
expect("two bones of one name are refused", /same name/.test(refusal(() => adaptCharacterScene(twin, { assetId })) ?? ""));
const kneeFile = await parse(bytes), helper = insertAbove(kneeFile, named(kneeFile, names.LeftLeg), { name: "", bone: false });
expect("a non-bone node between two bones is refused", /not a bone/.test(refusal(() => adaptCharacterScene(helper, { assetId })) ?? ""));
const unscaled = (await parse(bytes)).map(n => (n.name === "Armature" ? { ...n, scale: [1, 1, 1] } : n));
const scaledRoot = insertAbove(unscaled, named(unscaled, names.Hips), { name: "root", bone: true, scale: [0.01, 0.01, 0.01] }, named(unscaled, "Armature"));
expect("a joint with a scale is refused (a scaled armature above the joints is not)", /root has a scale/.test(refusal(() => adaptCharacterScene(scaledRoot, { assetId })) ?? ""), refusal(() => adaptCharacterScene(scaledRoot, { assetId })));

// --- (b) the project file -----------------------------------------------------------------------------------------------
const entry = createCharacterEntry({ id: "char-9", x: 1, ...fields }, 2);
expect("the entry keeps model, rig and report", entry.model === fields.model && isImportedCharacter(entry) && entry.rigImport.report.detected.id === "ue5");
expect("the entry is a copy", entry.rigImport !== fields.rigImport && entry.adaptedRig !== fields.adaptedRig);
const broken = createCharacterEntry({ id: "char-8", model: fields.model, adaptedRig: fields.adaptedRig }, 0);
expect("an entry without its rigImport is the default body", broken.model === "y-bot-tpose" && !("rigImport" in broken) && !("adaptedRig" in broken), broken.model);
const plain = createCharacterEntry({ id: "char-7", model: "x-bot-tpose" }, 0);
expect("a built-in entry gains no rig fields", plain.model === "x-bot-tpose" && !("rigImport" in plain));
expect("the file stays reachable", referencedAssetIds([{ stage: { characters: [entry] }, objects: [] }]).has(assetId));

registerCastRigs([entry]);
const spec = { schema: "cozyclay.motion-spec.v1", fps: 24 };

// --- (c) draw the stored file, its bind and a saved take without the page's rig objects
{
	const { assets, view } = await loadViewWasm();
	const rig = entry.model, bones = skeletonFor(rig).names;
	const rot = Array.from({ length: bones.length * 2 }, () => [0, 0, 0, 1]).flat();
	const track = encodeRawTrack({ rig, bones, frameCount: 2, rot, hips: [1, 1, 0, 1, 1, 2], objects: {} });
	const motionTake = { rig, placement: { position: [1, 0, 0] }, spec: { ...spec, raw: track } };
	const characters = [{ ...entry, x: 1, z: 0, rot: 0, motionTake }, { ...entry, id: "standing", x: -1, z: 0, rot: 0 }];
	const scene = { id: "s", stage: { characters }, objects: [], shotDocument: { frameCount: 2 } };
	const state = { doc: { activeSceneId: "s", scene }, cameras: {}, activeIs: "editor", frame: 0, selection: [] };
	const pane = [0, 0, 640, 360], setup = { window: [640, 360], dpr: 1, canvas: pane, buffer: [640, 360], mainPane: pane, frameCount: 2 };
	expect("the display reads the character file", assets.model(assetId, "model/gltf-binary", bytes).ok);
	view("view.open", { view: "actors", state, setup, planZoom: 1 });
	const draw = (frame, transforms = false) => view("view.draw", { view: "actors", frame, transforms });
	const bodies = frame => Object.fromEntries(draw(frame).items.filter(i => i.kind === "SkinnedMesh").map(i => [i.owner.characterPick, i.geometry.sum]));
	const before = bodies(0), after = bodies(1);
	const at = draw(1, true).rigs[entry.id]?.[names.Hips]?.position;
	expect("a raw take reaches the imported pelvis in world metres", at && Math.hypot(at[0] - 1, at[1] - 1, at[2] - 2) < 1e-5, JSON.stringify(at));
	expect("the moving actor deforms the file's skin", before[entry.id] && after[entry.id] && before[entry.id][2] !== after[entry.id][2]);
	expect("the other actor keeps its bind", before.standing && JSON.stringify(before.standing) === JSON.stringify(after.standing));
	expect("scrubbing back restores both skins", JSON.stringify(before) === JSON.stringify(bodies(0)));
	assets.forget(assetId);
	expect("forgetting the file drops both skins", Object.keys(bodies(0)).length === 0);
	view("view.close", { view: "actors" });
}

// --- (d) malformed entries -------------------------------------------------------------------------------------------------
const quiet = console.warn;
console.warn = () => {};
const BREAKS = { "a report without Hips": e => delete e.rigImport.report.retarget.Hips, "a bone without its localQuat": e => delete e.rigImport.raw.bones[3].localQuat,
	"a rig without landmarks": e => delete e.adaptedRig.landmarks };
Object.entries(BREAKS).forEach(([label, damage], n) => {
	const bad = structuredClone(fields), model = `rig-${String(n + 1).repeat(16)}-auto`;
	bad.model = model;
	damage(bad);
	const kept = createCharacterEntry({ id: "char-6", ...bad }, 0);
	expect(`${label}: dropped to the default body`, kept.model === "y-bot-tpose" && !("rigImport" in kept) && !isImportedCharacter(bad), kept.model);
	registerCastRigs([bad]);
	expect(`${label}: registers nothing`, importedRigData(model) === null && skeletonFor(model) === null);
});
console.warn = quiet;
expect("a valid entry still registers", isImportedCharacter(entry) && importedRigData(entry.model));
// a malformed imported character in the scene state (not normalized): the X Bot beside it still compiles, it is refused
const noLandmarks = structuredClone(fields), xBot = { id: "char-x", model: "x-bot-tpose", subject: "X", x: 0, y: 0, z: 0, rot: 0, scale: 1 };
noLandmarks.model = `rig-${"7".repeat(16)}-auto`;
delete noLandmarks.adaptedRig.landmarks;
const castState = { characters: [xBot, { id: "char-bad", subject: "Bad", x: 2, y: 0, z: 0, rot: 0, scale: 1, ...noLandmarks }], objects: [], frameCount: 400 };
const compiled = new Map(), motionOwner = { replace: (cid, t) => compiled.set(cid, t), motionFor: cid => compiled.get(cid) ?? null };
const actions = createStudioAppActions({ state: () => castState, storeDomain: name => (name === "motion" ? motionOwner : null) });
const idle = { ...spec, frames: 30, use: [{ skill: "standIdle", f0: 0, args: { at: [0, 0], heading: 0 } }] };
console.warn = () => {};
const xRun = refusal(() => actions.run("motion.compile", { characterId: "char-x", spec: idle, install: false }));
expect("an X Bot compiles beside a malformed imported character", xRun === null, xRun);
const badRun = refusal(() => actions.run("motion.compile", { characterId: "char-bad", spec: idle, install: false }));
expect("the malformed imported character's compile is refused with a sentence", /imported skeleton is incomplete/.test(badRun ?? ""), badRun);
console.warn = quiet;

// --- (e) a refused file is not stored ---------------------------------------------------------------------------------------
/** The .glb with its JSON chunk edited by `edit(json)`. */
function editGlb(glb, edit) {
	const view = Buffer.from(glb.buffer, glb.byteOffset, glb.length), size = view.readUInt32LE(12), json = JSON.parse(view.subarray(20, 20 + size).toString());
	edit(json);
	let text = JSON.stringify(json);
	text += " ".repeat((4 - (text.length % 4)) % 4);
	const head = Buffer.alloc(20), rest = view.subarray(20 + size);
	head.write("glTF", 0);
	head.writeUInt32LE(2, 4);
	head.writeUInt32LE(20 + text.length + rest.length, 8);
	head.writeUInt32LE(text.length, 12);
	head.writeUInt32LE(0x4e4f534a, 16);
	return new Uint8Array(Buffer.concat([head, Buffer.from(text), rest]));
}
let opened = 0;
globalThis.indexedDB = { open() { opened += 1; const req = {}; queueMicrotask(() => { req.error = new Error("stub store"); req.onerror?.(); }); return req; } };
const notes = [], app = { notify: note => notes.push(String(note)), storeDomain: () => null };
const scaledGlb = editGlb(bytes, json => { json.nodes.find(n => n.name === names.LeftLeg).scale = [1.5, 1.5, 1.5]; });
console.warn = () => {};
const refusedId = await addImportedCharacter(app, new File([scaledGlb], "scaled.glb"));
expect("a refused file is not stored (the asset store is not opened)", refusedId === null && opened === 0 && /has a scale/.test(notes.at(-1) ?? ""), `${opened} opens, ${notes.at(-1)}`);
await addImportedCharacter(app, new File([bytes], "good.glb"));
console.warn = quiet;
expect("a file that adapts opens the asset store to store it", opened === 1, `${opened} opens`);
delete globalThis.indexedDB;

console.log(failures ? `FAIL ${failures}` : "PASS all");
process.exit(failures ? 1 : 0);
