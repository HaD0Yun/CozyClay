import { Box3, Vector3 } from "three";

// Which meshes can put a shadow on anything, worked out from where they stand and where the light comes from.
const AXES = ["x", "y", "z"];

/** Whether `other`, moved toward the light, meets `caster`: then it lies in its shadow. Boxes that only touch do not. */
function shades(caster, other, toLight) {
	let enter = -Infinity, leave = Infinity;
	for (let i = 0; i < 3; i++) {
		const axis = AXES[i], low = caster.box.min[axis] - other.box.max[axis], high = caster.box.max[axis] - other.box.min[axis], speed = toLight[axis];
		if (speed === 0) { if (low >= 0 || high <= 0) return false; continue; }
		enter = Math.max(enter, Math.min(low / speed, high / speed));
		leave = Math.min(leave, Math.max(low / speed, high / speed));
	}
	if (leave <= 0 || enter >= leave) return false;
	return enter > 0 || other.depth < caster.depth; // sunk into each other: the one that reaches farther from the light
}

/** A convex mesh has no part that could shade another part of it. */
function isConvex({ geometry }) {
	const { position } = geometry.attributes, { index } = geometry, corners = index?.count ?? position.count;
	if (corners / 3 * position.count > 4e6) return false; // not worth finding out
	const a = new Vector3(), b = new Vector3(), c = new Vector3(), at = i => index ? index.getX(i) : i;
	geometry.computeBoundingSphere();
	const slack = geometry.boundingSphere.radius * 1e-4, points = new Float64Array(position.count * 3);
	for (let k = 0; k < position.count; k++) c.fromBufferAttribute(position, k).toArray(points, k * 3);
	for (let i = 0; i < corners; i += 3) {
		a.fromBufferAttribute(position, at(i)); b.fromBufferAttribute(position, at(i + 1)).sub(a); c.fromBufferAttribute(position, at(i + 2)).sub(a);
		if (b.cross(c).lengthSq() === 0) continue;
		b.normalize();
		const { x: ax, y: ay, z: az } = a, { x: bx, y: by, z: bz } = b;
		for (let k = 0; k < points.length; k += 3) if ((points[k] - ax) * bx + (points[k + 1] - ay) * by + (points[k + 2] - az) * bz > slack) return false;
	}
	return true;
}

/** Casters with nothing behind them, such as the ground. The shadow map need not cover them. */
export function idleCasters(scene, sun) {
	scene.updateMatrixWorld(true);
	const toLight = sun.getWorldPosition(new Vector3()).sub(sun.target.getWorldPosition(new Vector3())), rows = [];
	scene.traverse(mesh => {
		if (!mesh.isMesh || !mesh.receiveShadow) return;
		const box = new Box3().setFromObject(mesh);
		rows.push({ mesh, box, depth: AXES.reduce((sum, axis) => sum + Math.min(box.min[axis] * toLight[axis], box.max[axis] * toLight[axis]), 0) });
	});
	// Large things, such as the ground, lie in most shadows. Asked first, they settle nearly every caster at once.
	const spread = new Map(rows.map(row => [row, row.box.getSize(new Vector3()).lengthSq()])), others = [...rows].sort((a, b) => spread.get(b) - spread.get(a));
	return rows.filter(row => row.mesh.castShadow && !row.mesh.isInstancedMesh && !row.mesh.isSkinnedMesh
		&& others.every(other => other === row || !shades(row, other, toLight)) && isConvex(row.mesh)).map(row => row.mesh);
}
