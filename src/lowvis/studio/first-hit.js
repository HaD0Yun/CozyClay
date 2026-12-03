// The first hit of many parallel rays on a fixed set of meshes, the same as raycaster.intersectObjects(meshes, false)[0]
// of three.js, hit for hit: the same tests in the same order (Mesh.raycast and its _computeIntersections), with the same
// three.js math, over fewer triangles. A ray can only cross a triangle whose shadow along the ray's direction covers
// the ray's foot, so each mesh's triangles are put once into a grid of their shadows on a plane across that direction,
// and a ray tests only the triangles of the cell its foot falls in, in the order three.js tests them. Where three.js's
// own rounding decides a test, it is given the same triangles to decide on: a triangle of no area, or seen edge-on, is
// "crossed" by three.js anywhere along the line its shadow lies on (the pole triangles of a capsule under a ray on that
// line), so such a triangle is tested by every ray whose foot is on that line; and a ray that starts too far from a
// mesh for its tests to mean anything (a mesh scaled to nothing: no inverse) is raycast by three.js itself, as is a mesh
// three.js raycasts otherwise (its own raycast, a material per group, a ray of another direction).
// Browser and Node (three.js only).
//   firstHit(meshes) -> (raycaster) -> { distance, point } | undefined
import * as THREE from "three";

// The shadow of a triangle is widened by this much (metres in the mesh's own frame, times its size): a ray that
// crosses a triangle has its foot inside the triangle's exact shadow, and three.js rounds far below this.
const MARGIN = 1e-6;
// A triangle whose shadow is thinner than this (its doubled area over its longest side squared) is a line to three.js's
// test, which then passes or fails by rounding along that whole line.
const THIN = 1e-6;
// A ray that starts farther from a mesh than this many times its size is left to three.js (its rounding grows with
// that distance; within it, it stays far below MARGIN and THIN).
const FAR = 1e3;
const MAX_CELLS = 128;
const meshRaycast = THREE.Mesh.prototype.raycast;

/** The triangle starts (index-buffer positions, as three.js steps them) of one mesh, in a grid of their shadows along dir. */
function shadowGrid(mesh, dir) {
	const geometry = mesh.geometry, index = geometry.index, position = geometry.attributes.position, range = geometry.drawRange;
	const start = Math.max(0, range.start), end = Math.min(index !== null ? index.count : position.count, range.start + range.count);
	// a basis across dir
	const e1 = new THREE.Vector3(), e2 = new THREE.Vector3();
	e1.set(Math.abs(dir.x) < 0.9 ? 1 : 0, Math.abs(dir.x) < 0.9 ? 0 : 1, 0).cross(dir).normalize();
	e2.crossVectors(dir, e1).normalize();
	// thin: [triangle start, a point of its line (u, v), the line's direction (u, v), its longest side] per thin triangle
	const n = Math.max(0, Math.ceil((end - start) / 3)), boxes = new Float64Array(n * 4), always = [], thin = [];
	const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3();
	let u0 = Infinity, u1 = -Infinity, v0 = Infinity, v1 = -Infinity, k = 0;
	for (let i = start; i < end; i += 3, k++) {
		const ia = index !== null ? index.getX(i) : i, ib = index !== null ? index.getX(i + 1) : i + 1, ic = index !== null ? index.getX(i + 2) : i + 2;
		mesh.getVertexPosition(ia, a); mesh.getVertexPosition(ib, b); mesh.getVertexPosition(ic, c);
		const ua = a.dot(e1), ub = b.dot(e1), uc = c.dot(e1), va = a.dot(e2), vb = b.dot(e2), vc = c.dot(e2);
		const lo = Math.min(ua, ub, uc), hi = Math.max(ua, ub, uc), lo2 = Math.min(va, vb, vc), hi2 = Math.max(va, vb, vc);
		boxes[k * 4] = lo; boxes[k * 4 + 1] = hi; boxes[k * 4 + 2] = lo2; boxes[k * 4 + 3] = hi2;
		if (!(Number.isFinite(lo) && Number.isFinite(hi) && Number.isFinite(lo2) && Number.isFinite(hi2))) continue;
		u0 = Math.min(u0, lo); u1 = Math.max(u1, hi); v0 = Math.min(v0, lo2); v1 = Math.max(v1, hi2);
		// a shadow with no width: the line through its longest side (a shadow that is one point has no line: every ray)
		const ab = (ub - ua) ** 2 + (vb - va) ** 2, bc = (uc - ub) ** 2 + (vc - vb) ** 2, ca = (ua - uc) ** 2 + (va - vc) ** 2, longest = Math.max(ab, bc, ca);
		if (Math.abs((ub - ua) * (vc - va) - (uc - ua) * (vb - va)) > THIN * longest) continue;
		const side = Math.sqrt(longest), [pu, pv, qu, qv] = longest === ab ? [ua, va, ub, vb] : longest === bc ? [ub, vb, uc, vc] : [uc, vc, ua, va];
		if (side > 0) thin.push(i, pu, pv, (qu - pu) / side, (qv - pv) / side, side); else boxes[k * 4] = NaN;
	}
	const size = Number.isFinite(u0) ? Math.max(u1 - u0, v1 - v0, 1) : 1, pad = MARGIN * size;
	const cells = Math.max(1, Math.min(MAX_CELLS, Math.ceil(Math.sqrt(n / 4))));
	const du = Number.isFinite(u0) ? (u1 - u0 + 2 * pad) / cells || 1 : 1, dv = Number.isFinite(v0) ? (v1 - v0 + 2 * pad) / cells || 1 : 1;
	const grid = Array.from({ length: cells * cells }, () => []);
	const cellOf = (x, lo, d) => Math.min(cells - 1, Math.max(0, Math.floor((x - lo) / d)));
	k = 0;
	for (let i = start; i < end; i += 3, k++) {
		const lo = boxes[k * 4], hi = boxes[k * 4 + 1], lo2 = boxes[k * 4 + 2], hi2 = boxes[k * 4 + 3];
		// a shadow that is not finite may be crossed anywhere: every ray tests it
		if (!(Number.isFinite(lo) && Number.isFinite(hi) && Number.isFinite(lo2) && Number.isFinite(hi2))) { always.push(i); continue; }
		const ca = cellOf(lo - pad, u0 - pad, du), cb = cellOf(hi + pad, u0 - pad, du), cc = cellOf(lo2 - pad, v0 - pad, dv), cd = cellOf(hi2 + pad, v0 - pad, dv);
		for (let x = ca; x <= cb; x++) for (let y = cc; y <= cd; y++) grid[x * cells + y].push(i);
	}
	// the triangles a ray whose foot is (u, v) may cross, in the order three.js tests them
	return { dir: dir.clone(), far: FAR * size, triangles: (u, v) => {
		const inside = Number.isFinite(u0) && u >= u0 - pad && u <= u1 + pad && v >= v0 - pad && v <= v1 + pad;
		const cell = inside ? grid[cellOf(u, u0 - pad, du) * cells + cellOf(v, v0 - pad, dv)] : [];
		// the thin triangles whose line the foot is on (as far off it as the triangle is wide there, and the margin)
		let lined = null;
		for (let t = 0; t < thin.length; t += 6) {
			const x = u - thin[t + 1], y = v - thin[t + 2], along = x * thin[t + 3] + y * thin[t + 4], off = y * thin[t + 3] - x * thin[t + 4];
			if (Math.abs(off) <= pad + 2 * THIN * (Math.abs(along) + thin[t + 5])) (lined ??= []).push(thin[t]);
		}
		if (!always.length && !lined) return cell;
		return [...new Set([...cell, ...always, ...(lined ?? [])])].sort((p, q) => p - q);
	}, e1, e2 };
}

/** raycaster.intersectObjects(meshes, false)[0], for any number of rays that share one direction. */
export function firstHit(meshes) {
	const grids = new Map(), sphere = new THREE.Sphere(), local = new THREE.Ray(), recast = new THREE.Ray(), sphereHitAt = new THREE.Vector3(), inverse = new THREE.Matrix4();
	const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), point = new THREE.Vector3();
	return raycaster => {
		const intersects = [];
		for (const mesh of meshes) {
			if (!mesh.layers.test(raycaster.layers)) continue; // Raycaster intersect()
			const geometry = mesh.geometry, material = mesh.material;
			if (mesh.raycast !== meshRaycast || Array.isArray(material)) { mesh.raycast(raycaster, intersects); continue; }
			// Mesh.raycast
			if (material === undefined) continue;
			if (geometry.boundingSphere === null) geometry.computeBoundingSphere();
			sphere.copy(geometry.boundingSphere); sphere.applyMatrix4(mesh.matrixWorld);
			recast.copy(raycaster.ray).recast(raycaster.near);
			if (sphere.containsPoint(recast.origin) === false) {
				if (recast.intersectSphere(sphere, sphereHitAt) === null) continue;
				if (recast.origin.distanceToSquared(sphereHitAt) > (raycaster.far - raycaster.near) ** 2) continue;
			}
			inverse.copy(mesh.matrixWorld).invert();
			local.copy(raycaster.ray).applyMatrix4(inverse);
			if (geometry.boundingBox !== null && local.intersectsBox(geometry.boundingBox) === false) continue;
			// Mesh._computeIntersections over the triangles whose shadow holds the ray's foot (the grid is built once per
			// mesh and direction; a ray of another direction is raycast by three.js)
			let grid = grids.get(mesh);
			if (!grid) { grid = shadowGrid(mesh, local.direction); grids.set(mesh, grid); }
			if (!grid.dir.equals(local.direction)) { mesh.raycast(raycaster, intersects); continue; }
			// too far from the mesh, or from nowhere (no inverse): three.js itself
			if (!(local.origin.distanceTo(geometry.boundingSphere.center) <= grid.far)) { mesh.raycast(raycaster, intersects); continue; }
			const index = geometry.index;
			for (const i of grid.triangles(local.origin.dot(grid.e1), local.origin.dot(grid.e2))) {
				mesh.getVertexPosition(index !== null ? index.getX(i) : i, a);
				mesh.getVertexPosition(index !== null ? index.getX(i + 1) : i + 1, b);
				mesh.getVertexPosition(index !== null ? index.getX(i + 2) : i + 2, c);
				// checkIntersection
				const hit = material.side === THREE.BackSide ? local.intersectTriangle(c, b, a, true, point) : local.intersectTriangle(a, b, c, material.side === THREE.FrontSide, point);
				if (hit === null) continue;
				const world = point.clone().applyMatrix4(mesh.matrixWorld), distance = raycaster.ray.origin.distanceTo(world);
				if (distance < raycaster.near || distance > raycaster.far) continue;
				intersects.push({ distance, point: world, object: mesh });
			}
		}
		intersects.sort((p, q) => p.distance - q.distance); // Raycaster ascSort
		return intersects[0];
	};
}
