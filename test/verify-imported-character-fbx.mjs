#!/usr/bin/env node
// A character imported from an FBX file (character-import.js), without a browser. three's FBXLoader nests a same-name
// copy of every bone that two skinned meshes share; the import folds the copies. The source here is that shape built
// by hand: the rig character's skeleton (the kernel's rig file, src/kernel/rig-kernel.js rigFile: 65 bones, named as
// saved takes name them) with a same-name copy under 64 of them, each at its bone's place (129 bones, 65 names).
//   (a) adaptCharacterScene reads 65 joints and detects mixamo; a copy that moved off its bone is still refused.
import * as THREE from "three";
import { rigFile } from "../src/kernel/rig-kernel.js";
import { adaptCharacterScene } from "../src/character-import.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const refusal = fn => { try { fn(); return null; } catch (error) { return error.message; } };
/** The rig file's bones under a group: each at its local place and turn, its name with the prefix saved takes carry. */
function rigSkeleton(model) {
	const rig = rigFile(model), root = new THREE.Group();
	const bones = rig.bones.map(({ name, localPos, localQuat }) => {
		const bone = new THREE.Bone();
		bone.name = `mixamorig${name}`;
		bone.position.fromArray(localPos);
		bone.quaternion.fromArray(localQuat);
		return bone;
	});
	rig.bones.forEach(({ parent }, i) => { if (parent >= 0) bones[parent].add(bones[i]); });
	root.add(bones[0]);
	return root;
}
const parse = () => {
	const root = rigSkeleton("x-bot-tpose"), bones = [];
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

console.log(failures ? `FAIL ${failures}` : "PASS all");
process.exit(failures ? 1 : 0);
