// The rig character's model, made here instead of read from a file: the bones of the rig JSON (src/motion3/rigs) and a
// skin that is the figure the Studio draws (src/lowvis/looks). A drawn part hangs on one of the look's joints; the rig
// has finer bones under some of them (a second spine bone, the shoulders, the toes), and what the Studio measures on
// the skin (floor contact, the collision body) expects each of those to carry its own stretch. So a part is cut into
// small triangles and each goes to the nearest bone among its joint's bone and the finer bones under it. Fingers are
// left out: a hand is one piece.
// Shape of the result, which playback, IK, the physics surface, ghosts and part colours read: a Group in centimetres
// (callers scale it by 0.01) holding the root bone and two skinned meshes on one skeleton, `Figure_Surface` (the body)
// and `Figure_Joints` (the dark parts: soles, eyes), with position, normal, uv, skinIndex and skinWeight.
import * as THREE from "three";
import { LOOKS } from "./lowvis/looks/index.js";
import { JOINTS, SOURCE_REST_QUAT } from "./lowvis/rig17.js";
import { FIGURE } from "./lowvis/studio/figure.js";
import xBot from "./motion3/rigs/x-bot-tpose.json" with { type: "json" };
import yBot from "./motion3/rigs/y-bot-tpose.json" with { type: "json" };

const RIGS = { "x-bot-tpose": xBot, "y-bot-tpose": yBot };
/** Bone names carry this prefix, as saved takes and poses name them. */
const PREFIX = "mixamorig";
const CM = 100;

function bonesOf(rig) {
	const bones = rig.bones.map(({ name, localPos, localQuat }) => {
		const bone = new THREE.Bone();
		bone.name = `${PREFIX}${name}`;
		bone.position.fromArray(localPos);
		bone.quaternion.fromArray(localQuat);
		return bone;
	});
	rig.bones.forEach(({ parent }, i) => { if (parent >= 0) bones[parent].add(bones[i]); });
	return bones;
}

const FINGER = /Hand(Thumb|Index|Middle|Ring|Pinky)/;
/** Longest edge of a skin triangle where a part is shared between bones (cm). */
const EDGE = 2;

/** Per look joint: the bones that share its parts, as [{ bone (index), a, b (the bone's stretch, cm, bind world) }]:
 *  the joint's own bone and every bone under it down to the next joint, each with a child bone to run to. */
function carriers(rig, bones) {
	const joint = new Set(JOINTS), at = i => bones[i].getWorldPosition(new THREE.Vector3());
	const children = rig.bones.map(() => []);
	rig.bones.forEach(({ parent }, i) => { if (parent >= 0) children[parent].push(i); });
	return Object.fromEntries(JOINTS.map(name => {
		const own = rig.bones.findIndex(b => b.name === name), list = [], open = [own];
		while (open.length) {
			const i = open.pop(), next = children[i];
			if (next.length || i === own) list.push({ bone: i, a: at(i), b: next.length ? at(next[0]) : at(i) });
			for (const c of next) if (!joint.has(rig.bones[c].name) && !FINGER.test(rig.bones[c].name)) open.push(c);
		}
		return [name, list];
	}));
}

/** `geometry` (not indexed) with every triangle cut until no edge is longer than `edge`; position, normal and uv kept. */
function cut(geometry, edge) {
	const a = geometry.attributes, names = ["position", "normal", "uv"].filter(n => a[n]), out = Object.fromEntries(names.map(n => [n, []]));
	const P = i => new THREE.Vector3().fromBufferAttribute(a.position, i);
	for (let i = 0; i + 2 < a.position.count; i += 3) {
		const p = [P(i), P(i + 1), P(i + 2)], n = Math.max(1, Math.ceil(Math.max(p[0].distanceTo(p[1]), p[1].distanceTo(p[2]), p[2].distanceTo(p[0])) / edge));
		const put = (u, v) => { for (const name of names) { const size = a[name].itemSize, arr = a[name].array; for (let k = 0; k < size; k++) out[name].push(arr[i * size + k] * (1 - (u + v) / n) + arr[(i + 1) * size + k] * (u / n) + arr[(i + 2) * size + k] * (v / n)); } };
		for (let u = 0; u < n; u++) for (let v = 0; u + v < n; v++) {
			put(u, v); put(u + 1, v); put(u, v + 1);
			if (u + v + 1 < n) { put(u + 1, v); put(u + 1, v + 1); put(u, v + 1); }
		}
	}
	const result = new THREE.BufferGeometry();
	for (const name of names) result.setAttribute(name, new THREE.BufferAttribute(new Float32Array(out[name]), a[name].itemSize));
	return result;
}

/** The look's drawn meshes at the rig's bind pose, as [{ material, geometry (cm, bind world), bones (one index per triangle) }]. */
function drawnParts(rig, bones, look) {
	const index = Object.fromEntries(rig.bones.map((b, i) => [b.name, i])), share = carriers(rig, bones);
	const body = (LOOKS[look] ?? LOOKS.block)({});
	const pos = new Float32Array(JOINTS.length * 3), quat = new Float32Array(JOINTS.length * 4);
	const p = new THREE.Vector3(), q = new THREE.Quaternion(), rest = new THREE.Quaternion();
	JOINTS.forEach((joint, j) => {
		const bone = bones[index[joint]];
		bone.getWorldPosition(p).divideScalar(CM).toArray(pos, j * 3);
		// a look's joint turn is its world turn from rest (rig17.js)
		bone.getWorldQuaternion(q).multiply(rest.fromArray(SOURCE_REST_QUAT[j]).invert()).toArray(quat, j * 4);
	});
	body.setPose(pos, quat, 0);
	body.object3D.updateMatrixWorld(true);
	const groups = body.object3D.children, toCm = new THREE.Matrix4().makeScale(CM, CM, CM), parts = [];
	const line = new THREE.Line3(), near = new THREE.Vector3();
	body.object3D.traverse(node => {
		if (!node.isMesh || !node.geometry?.attributes?.position) return;
		let top = node, shown = node.visible;
		while (top.parent && top.parent !== body.object3D) { top = top.parent; shown &&= top.visible; }
		const joint = groups.indexOf(top);
		if (!shown || joint < 0 || joint >= JOINTS.length) return;
		let geometry = (node.geometry.index ? node.geometry.toNonIndexed() : node.geometry.clone()).applyMatrix4(toCm.clone().multiply(node.matrixWorld));
		if (!geometry.attributes.normal) geometry.computeVertexNormals();
		const list = share[JOINTS[joint]];
		if (list.length > 1) { const whole = geometry; geometry = cut(whole, EDGE); whole.dispose(); }
		const at = geometry.attributes.position, owners = new Uint16Array(at.count / 3);
		for (let t = 0; t < owners.length; t++) {
			p.fromBufferAttribute(at, t * 3).add(near.fromBufferAttribute(at, t * 3 + 1)).add(near.fromBufferAttribute(at, t * 3 + 2)).divideScalar(3);
			let best = Infinity;
			owners[t] = list[0].bone;
			for (const { bone, a, b } of list) {
				const d = line.set(a, b).closestPointToPoint(p, true, near).distanceToSquared(p);
				if (d < best) { best = d; owners[t] = bone; }
			}
		}
		parts.push({ material: [node.material].flat()[0], geometry, bones: owners });
	});
	body.object3D.traverse(node => { node.geometry?.dispose(); for (const m of [node.material].flat()) m?.dispose?.(); });
	return parts;
}

function skinned(name, parts, skeleton) {
	const count = parts.reduce((n, part) => n + part.geometry.attributes.position.count, 0);
	const position = new Float32Array(count * 3), normal = new Float32Array(count * 3), uv = new Float32Array(count * 2);
	const skinIndex = new Uint16Array(count * 4), skinWeight = new Float32Array(count * 4);
	let at = 0;
	for (const { bones, geometry } of parts) {
		const a = geometry.attributes, n = a.position.count;
		position.set(a.position.array, at * 3);
		normal.set(a.normal.array, at * 3);
		if (a.uv) uv.set(a.uv.array, at * 2);
		for (let i = 0; i < n; i++) { skinIndex[(at + i) * 4] = bones[Math.floor(i / 3)]; skinWeight[(at + i) * 4] = 1; }
		at += n;
		geometry.dispose();
	}
	const geometry = new THREE.BufferGeometry();
	geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
	geometry.setAttribute("skinIndex", new THREE.BufferAttribute(skinIndex, 4));
	geometry.setAttribute("skinWeight", new THREE.BufferAttribute(skinWeight, 4));
	geometry.setAttribute("normal", new THREE.BufferAttribute(normal, 3));
	geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
	const mesh = new THREE.SkinnedMesh(geometry, new THREE.MeshStandardMaterial({ roughness: 0.66, metalness: 0 }));
	mesh.name = name;
	mesh.bind(skeleton, new THREE.Matrix4());
	return mesh;
}

/**
 * A new rig character model of `model` ("x-bot-tpose", "y-bot-tpose") with the skin of `look` (a name of
 * src/lowvis/looks; default: the look the Studio draws rig characters in). Throws for another model.
 */
export function buildRigModel(model, look = FIGURE ?? "block") {
	const rig = RIGS[model];
	if (!rig) throw new Error(`Could not load character model ${model}: no such rig`);
	const root = new THREE.Group(), bones = bonesOf(rig);
	root.add(bones[0]);
	root.updateMatrixWorld(true);
	const skeleton = new THREE.Skeleton(bones), parts = drawnParts(rig, bones, look);
	// the body is the material most of the vertices are drawn in; every other part is a dark one
	const size = new Map();
	for (const part of parts) size.set(part.material, (size.get(part.material) ?? 0) + part.geometry.attributes.position.count);
	const main = [...size].sort((a, b) => b[1] - a[1])[0]?.[0];
	const surface = parts.filter(part => part.material === main), dark = parts.filter(part => part.material !== main);
	root.add(skinned("Figure_Surface", surface, skeleton));
	if (dark.length) root.add(skinned("Figure_Joints", dark, skeleton));
	root.updateMatrixWorld(true);
	return root;
}
