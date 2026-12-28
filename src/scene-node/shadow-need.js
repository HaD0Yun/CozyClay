import { Box3, Vector3 } from "three";

// Which meshes can put a shadow on anything, worked out from where they stand and where the light comes from.
const AXES = ["x", "y", "z"];

/** Whether `other`, moved toward the light, meets `caster`: then it lies in its shadow. Boxes that only touch do not. */
function shades(caster, other, toLight) {
	let enter = -Infinity, leave = Infinity;
	for (const axis of AXES) {
		const low = caster.min[axis] - other.max[axis], high = caster.max[axis] - other.min[axis], speed = toLight[axis];
		if (speed === 0) { if (low >= 0 || high <= 0) return false; continue; }
		enter = Math.max(enter, Math.min(low / speed, high / speed));
		leave = Math.min(leave, Math.max(low / speed, high / speed));
	}
	if (leave <= 0 || enter >= leave) return false;
	const depth = box => AXES.reduce((sum, axis) => sum + Math.min(box.min[axis] * toLight[axis], box.max[axis] * toLight[axis]), 0);
	return enter > 0 || depth(other) < depth(caster); // sunk into each other: the one that reaches farther from the light
}

/** A convex mesh has no part that could shade another part of it. */
function isConvex({ geometry }) {
	const { position } = geometry.attributes, { index } = geometry, corners = index?.count ?? position.count;
	if (corners / 3 * position.count > 4e6) return false; // not worth finding out
	const a = new Vector3(), b = new Vector3(), c = new Vector3(), p = new Vector3(), at = i => index ? index.getX(i) : i;
	geometry.computeBoundingSphere();
	const slack = geometry.boundingSphere.radius * 1e-4;
	for (let i = 0; i < corners; i += 3) {
		a.fromBufferAttribute(position, at(i)); b.fromBufferAttribute(position, at(i + 1)).sub(a); c.fromBufferAttribute(position, at(i + 2)).sub(a);
		if (b.cross(c).lengthSq() === 0) continue;
		b.normalize();
		for (let k = 0; k < position.count; k++) if (p.fromBufferAttribute(position, k).sub(a).dot(b) > slack) return false;
	}
	return true;
}

/** Casters with nothing behind them, such as the ground. The shadow map need not cover them. */
export function idleCasters(scene, sun) {
	scene.updateMatrixWorld(true);
	const toLight = sun.getWorldPosition(new Vector3()).sub(sun.target.getWorldPosition(new Vector3())), rows = [];
	scene.traverse(mesh => {
		if (mesh.isMesh && mesh.receiveShadow) rows.push({ mesh, box: new Box3().setFromObject(mesh) });
	});
	return rows.filter(({ mesh, box }) => mesh.castShadow && !mesh.isInstancedMesh && !mesh.isSkinnedMesh
		&& rows.every(other => other.mesh === mesh || !shades(box, other.box, toLight)) && isConvex(mesh)).map(row => row.mesh);
}
