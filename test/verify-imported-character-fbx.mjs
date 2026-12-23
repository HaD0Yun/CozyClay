#!/usr/bin/env node
// Imported bones follow authored playback samples without a motion compiler.
import * as THREE from "three";
import { buildRigModel } from "../src/rig-model.js";
import { adaptCharacterScene } from "../src/character-import.js";
import { registerCastRigs } from "../src/character-rig.js";
import { playTakeFrame } from "../src/character-playback.js";
import { buildImportedRig } from "../src/imported-rig-root.js";
import { createCharacterEntry } from "../src/scenes.js";
import { skeletonFor } from "../src/motion3/rigs/index.js";
import { playbackSample } from "./fixtures/playback-sample.mjs";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const refusal = fn => { try { fn(); return null; } catch (error) { return error.message; } };
const parse = () => {
	const root = buildRigModel("x-bot-tpose"), bones = [];
	root.traverse(o => { if (o.isBone) bones.push(o); });
	for (const bone of bones.slice(0, -1)) { const copy = new THREE.Bone(); copy.name = bone.name; bone.add(copy); }
	root.updateMatrixWorld(true);
	return root;
};

// --- (a) read and adapt -----------------------------------------------------------------------------------------------
const source = parse(), all = [];
source.traverse(o => { if (o.isBone) all.push(o); });
const copies = all.filter(o => o.parent?.isBone && o.parent.name === o.name);
expect("the file nests same-name copies (the case under test)", all.length === 129 && new Set(all.map(o => o.name)).size === 65 && copies.length === 64,
	`${all.length} bones, ${copies.length} copies`);
const assetId = `mesh-${"cd".repeat(16)}`, fields = adaptCharacterScene(source, { assetId, name: "x-bot-fbx" });
const { report, raw, sources } = fields.rigImport;
expect("reads one joint per name", raw.bones.length === 65 && new Set(sources).size === 65, raw.bones.length);
expect("detects the mixamo names", report.detected.id === "mixamo" && report.missing.length === 0, JSON.stringify(report.detected));
const moved = parse();
let copy = null;
moved.traverse(o => { if (!copy && o.isBone && o.parent?.isBone && o.parent.name === o.name) copy = o; });
copy.position.x += 1;
expect("a same-name bone off its parent's place is still refused", /same name/.test(refusal(() => adaptCharacterScene(moved, { assetId })) ?? ""));

// --- (b) playback ---------------------------------------------------------------------------------------------------------
const entry = createCharacterEntry({ id: "char-9", x: 0, ...fields }, 0);
registerCastRigs([entry]);
const sk = skeletonFor(entry.model);
const { take, frames } = playbackSample(sk, entry.model);
const rig = buildImportedRig(source, entry), stage = new THREE.Group();
stage.add(rig);
const JOINTS = ["Hips", "LeftFoot", "RightFoot", "LeftHand", "RightHand", "Head"], at = o => o.getWorldPosition(new THREE.Vector3());
const nested = [];
rig.traverse(o => { if (o.isBone && o.parent?.isBone && o.parent.name === o.name) nested.push(o); });
let worst = 0, drift = 0;
for (const f of [0, 1, take.frameCount - 1]) {
	playTakeFrame(rig, take, f);
	stage.updateMatrixWorld(true);
	for (const n of JOINTS) worst = Math.max(worst, at(rig.getObjectByName(report.retarget[n].source)).distanceTo(new THREE.Vector3(...frames[f].P[sk.index[n]])));
	for (const o of nested) drift = Math.max(drift, at(o).distanceTo(at(o.parent)));
}
expect("the file's bones play the take at the authored joints (< 0.1 mm)", worst < 1e-4, `${(worst * 1000).toFixed(4)} mm`);
console.log(`  worst joint ${(worst * 1000).toExponential(2)} mm over 3 frames x ${JOINTS.length} joints`);
expect("every nested copy stays on its bone (< 0.1 mm)", nested.length === 64 && drift < 1e-4, `${nested.length} copies, ${(drift * 1000).toFixed(4)} mm`);
const hips = rig.getObjectByName(report.retarget.Hips.source), bindAt = raw.bones[sources.indexOf(report.retarget.Hips.source)].localPos;
expect("the pelvis moved off its bind", Math.hypot(...hips.position.toArray().map((v, i) => v - bindAt[i])) > 1);

console.log(failures ? `FAIL ${failures}` : "PASS all");
process.exit(failures ? 1 : 0);
