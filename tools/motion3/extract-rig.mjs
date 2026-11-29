// Write a rig character model's bind skeleton plus measured face/body landmarks to
// src/motion3/rigs/<model>.json for the motion3 compiler. The model is the one src/rig-model.js makes from that
// same file's bones, so the bones come back as they were and the landmarks are measured on the skin as drawn.
// Run once per rig: node tools/motion3/extract-rig.mjs x-bot-tpose
// The files in the repository were fitted to the rig's earlier skin and are kept as they are: motion3 takes are pinned
// to them (test/motion3). Running this refits the file to the figure as drawn and moves those pins.
import fs from "node:fs";
import path from "node:path";
import * as THREE from "three";
import { buildRigModel } from "../../src/rig-model.js";
import { skinSamples } from "./skin-samples.mjs";

const model = process.argv[2] ?? "x-bot-tpose";
const root = buildRigModel(model);
root.updateMatrixWorld(true);
let mesh = null;
root.traverse(o => { if (o.isSkinnedMesh && !mesh) mesh = o; });
const bones = mesh.skeleton.bones;
const idx = new Map(bones.map((b, i) => [b, i]));
const name = b => b.name.replace(/^mixamorig:?/, "");
const v = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3();
const most = values => values.reduce((a, b) => Math.max(a, b), -Infinity), least = values => values.reduce((a, b) => Math.min(a, b), Infinity);
const out = { model, units: "cm", mesh: mesh.name, bones: bones.map(b => {
	b.matrixWorld.decompose(v, q, s);
	return { name: name(b), parent: idx.has(b.parent) ? idx.get(b.parent) : -1, localPos: b.position.toArray(), localQuat: b.quaternion.toArray(),
		worldPos: v.toArray(), worldQuat: q.toArray() };
}) };
// Points over the body's skin at the bind pose, in world space, 2 mm apart at most.
const samples = skinSamples(root, 0.2), P = samples.filter(e => e.mesh === mesh.name).map(e => e.p);
const B = n => out.bones.find(b => b.name === n).worldPos;
const head = B("Head"), neck = B("Neck");
// HeadTop_End is not in every rig (Y Bot has none): fall back to the highest skin vertex.
const top = out.bones.find(b => b.name === "HeadTop_End")?.worldPos
	?? [head[0], most(P.filter(p => p[1] > head[1]).map(p => p[1])), head[2]];
// Head profile on the mid-sagittal strip |x| < 1.5 cm: the face is the front (+z) silhouette.
const strip = P.filter(p => Math.abs(p[0]) < 1.5 && p[1] > neck[1] && p[1] < top[1] + 2);
const rows = [];
for (let y = Math.floor(neck[1]); y < top[1]; y += 1) {
	const r = strip.filter(p => p[1] >= y && p[1] < y + 1);
	if (r.length) rows.push({ y: y + 0.5, front: most(r.map(p => p[2])), back: least(r.map(p => p[2])) });
}
// Head skin only: from 6 cm below the head joint up, inside |x| < 12 cm (keeps the shoulders out).
const headVerts = P.filter(p => p[1] > head[1] - 6 && Math.abs(p[0]) < 12);
const ext = k => [least(headVerts.map(p => p[k])), most(headVerts.map(p => p[k]))];
const hb = { x: ext(0), y: ext(1), z: ext(2) };
// The bot head has no modelled mouth: put it 16% of the head height above the chin, on
// the front silhouette (interpolated from the profile rows), 0.3 cm proud of the skin.
const mouthY = hb.y[0] + 0.16 * (hb.y[1] - hb.y[0]);
const near = rows.filter(r => r.front > 0).sort((a, b) => Math.abs(a.y - mouthY) - Math.abs(b.y - mouthY)).slice(0, 3);
const mouthZ = most(near.map(r => r.front)) + 0.3;
// The left foot's skin (every skinned mesh, the points LeftFoot/LeftToe* carry,
// the membership the verify_result floor measure uses). QA's ball and tip sole points ride the
// ToeBase and Toe_End joints this far down (cm, to the mm; < 0: the skin is above the joint):
// ball = the lowest skin under the toe pad (from ToeBase halfway to Toe_End), tip = the lowest
// skin in the front 1.5 cm of the foot.
const footSkin = samples.filter(e => /LeftFoot|LeftToe/.test(e.bone)).map(e => e.p);
const toe = B("LeftToeBase"), toeEnd = B("LeftToe_End"), front = most(footSkin.map(p => p[2]));
const lowest = (z0, z1) => least(footSkin.filter(p => p[2] >= z0 && p[2] <= z1).map(p => p[1]));
const mm = x => Math.round(x * 10) / 10 || 0;
out.landmarks = {
	// all in bind-pose world cm; the compiler re-expresses them in the Head bone frame
	mouth: [0, mouthY, mouthZ],
	headEllipsoid: { centre: [(hb.x[0] + hb.x[1]) / 2, (hb.y[0] + hb.y[1]) / 2, (hb.z[0] + hb.z[1]) / 2],
		radii: [(hb.x[1] - hb.x[0]) / 2, (hb.y[1] - hb.y[0]) / 2, (hb.z[1] - hb.z[0]) / 2] },
	headJoint: head, headTop: top,
	sole: { ball: mm(toe[1] - lowest(toe[2], (toe[2] + toeEnd[2]) / 2)), tip: mm(toeEnd[1] - lowest(front - 1.5, front)) },
};
const file = path.resolve("src/motion3/rigs", `${model}.json`);
fs.mkdirSync(path.dirname(file), { recursive: true });
fs.writeFileSync(file, JSON.stringify(out));
console.log(JSON.stringify({ file, bones: out.bones.length, verts: P.length, landmarks: out.landmarks }));
