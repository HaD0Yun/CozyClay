// Points over the skin of a rig model (src/rig-model.js) at its bind pose, for the measures that need more than the
// corners of a flat-faced figure: each triangle is covered by a grid of points at most `spacing` apart, each with the
// triangle's normal and the bone that carries the triangle (the dominant bone of its first corner).
// Returns [{ p: [x, y, z] (the model's units, world), n: unit normal, bone: bone name, mesh: mesh name }].
import * as THREE from "three";

export function skinSamples(root, spacing) {
	root.updateMatrixWorld(true);
	const out = [];
	root.traverse(mesh => {
		const g = mesh.isSkinnedMesh && mesh.geometry.attributes;
		if (!g?.skinIndex) return;
		const index = mesh.geometry.index, count = index ? index.count : g.position.count;
		const corner = i => new THREE.Vector3().fromBufferAttribute(g.position, index ? index.getX(i) : i).applyMatrix4(mesh.matrixWorld);
		const boneOf = i => {
			const v = index ? index.getX(i) : i;
			let best = 0;
			for (let k = 1; k < 4; k++) if (g.skinWeight.getComponent(v, k) > g.skinWeight.getComponent(v, best)) best = k;
			return mesh.skeleton.bones[g.skinIndex.getComponent(v, best)].name;
		};
		for (let i = 0; i + 2 < count; i += 3) {
			const a = corner(i), b = corner(i + 1), c = corner(i + 2), ab = b.clone().sub(a), ac = c.clone().sub(a);
			const n = new THREE.Vector3().crossVectors(ab, ac);
			if (n.lengthSq() === 0) continue;
			n.normalize();
			const steps = Math.max(1, Math.ceil(Math.max(ab.length(), ac.length(), b.distanceTo(c)) / spacing)), bone = boneOf(i);
			for (let u = 0; u <= steps; u++) for (let v = 0; u + v <= steps; v++) {
				out.push({ p: a.clone().addScaledVector(ab, u / steps).addScaledVector(ac, v / steps).toArray(), n: n.toArray(), bone, mesh: mesh.name });
			}
		}
	});
	return out;
}
