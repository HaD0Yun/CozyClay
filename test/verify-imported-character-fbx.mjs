#!/usr/bin/env node
// A character imported from an FBX file (character-import.js), without a browser. The FBX reader (three's FBXLoader
// ported to the kernel) nests a same-name copy of every bone that two skinned meshes share; the import folds the
// copies. The source here is that shape built by hand: the rig character's skeleton (the kernel's rig file,
// src/kernel/rig-kernel.js rigFile: 65 bones, named as saved takes name them) with a same-name copy under 64 of them,
// each at its bone's place (129 bones, 65 names), handed over as the reader's node list (kernel/model-file-kernel.js
// modelNodes).
//   (a) adaptCharacterScene reads 65 joints and detects mixamo; a copy that moved off its bone is still refused.
import { rigFile } from "../src/kernel/rig-kernel.js";
import { adaptCharacterScene } from "../src/character-import.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const refusal = fn => { try { fn(); return null; } catch (error) { return error.message; } };
/**
 * The tree as the model reader lists it: { name, parent, position, quaternion, scale, bone } in walk order. A group
 * holds the rig file's bones, each at its local place and turn with the prefix saved takes carry; every bone but the
 * last gets a same-name copy as its last child, at its own place.
 */
const parse = () => {
	const rig = rigFile("x-bot-tpose");
	const kids = rig.bones.map(() => []), roots = [];
	rig.bones.forEach(({ parent }, i) => (parent >= 0 ? kids[parent] : roots).push(i));
	const nodes = [{ name: "", parent: -1, position: [0, 0, 0], quaternion: [0, 0, 0, 1], scale: [1, 1, 1], bone: false }];
	const last = rig.bones.length - 1;
	const visit = (i, parent) => {
		const { name, localPos, localQuat } = rig.bones[i], at = nodes.length, full = `mixamorig${name}`;
		nodes.push({ name: full, parent, position: [...localPos], quaternion: [...localQuat], scale: [1, 1, 1], bone: true });
		for (const c of kids[i]) visit(c, at);
		if (i !== last) nodes.push({ name: full, parent: at, position: [0, 0, 0], quaternion: [0, 0, 0, 1], scale: [1, 1, 1], bone: true });
	};
	for (const r of roots) visit(r, 0);
	return nodes;
};

// --- (a) read and adapt -----------------------------------------------------------------------------------------------
const source = parse(), all = source.filter(n => n.bone);
const copies = all.filter(n => source[n.parent]?.bone && source[n.parent].name === n.name);
expect("the file nests same-name copies (the case under test)", all.length === 129 && new Set(all.map(o => o.name)).size === 65 && copies.length === 64,
	`${all.length} bones, ${copies.length} copies`);
const assetId = `mesh-${"cd".repeat(16)}`, fields = adaptCharacterScene(source, { assetId, name: "x-bot-fbx" });
const { report, raw, sources } = fields.rigImport;
expect("reads one joint per name", raw.bones.length === 65 && new Set(sources).size === 65, raw.bones.length);
expect("detects the mixamo names", report.detected.id === "mixamo" && report.missing.length === 0, JSON.stringify(report.detected));
const moved = parse();
const copy = moved.find(n => n.bone && moved[n.parent]?.bone && moved[n.parent].name === n.name);
copy.position[0] += 1;
expect("a same-name bone off its parent's place is still refused", /same name/.test(refusal(() => adaptCharacterScene(moved, { assetId })) ?? ""));

console.log(failures ? `FAIL ${failures}` : "PASS all");
process.exit(failures ? 1 : 0);
