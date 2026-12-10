// The Studio's drawn-scene measures as the JS measured them over a three.js scene (the original tops.js objectTops and
// gaps.js contactGaps), kept for the tests that draw their own stage in Node: the draft harness's describe tops and the
// contact gaps tests. The page measures the scene its viewport session draws with the kernel instead (crate cc-measure
// page.rs over cc-told's ports, src/kernel/measure-kernel.js); this file is the tests' stand-in for it, not product code.
// objectTops casts three.js's own raycast (Raycaster.intersectObjects(meshes, false)[0]), which the deleted first-hit.js
// matched bit for bit before the page left three.js.
//   objectTops(root, options) -> [{ y, x0, z0, x1, z1 }]
//   contactGaps(sceneOf) -> query(args): the live query contact_gaps over the scene sceneOf() returns
import * as THREE from "three";

/** A triangle soup's nearest point and first ray hit, read triangle by triangle (what the tests asked of a bounding
 *  volume tree; the soups of a test's stage are small): `closestPointToPoint(q)` -> { point, distance, faceIndex } or
 *  null, `raycastFirst(ray)` -> { point, distance, faceIndex } or null, both sides of every face. */
class Soup {
	constructor(geometry) {
		this.geometry = geometry;
	}
	*triangles() {
		const position = this.geometry.getAttribute("position"), tri = new THREE.Triangle();
		for (let f = 0; f < position.count / 3; f++) yield [f, tri.setFromAttributeAndIndices(position, f * 3, f * 3 + 1, f * 3 + 2)];
	}
	closestPointToPoint(q) {
		let best = null;
		const at = new THREE.Vector3();
		for (const [faceIndex, tri] of this.triangles()) {
			tri.closestPointToPoint(q, at);
			const distance = at.distanceTo(q);
			if (!best || distance < best.distance) best = { point: at.clone(), distance, faceIndex };
		}
		return best;
	}
	raycastFirst(ray) {
		let best = null;
		const at = new THREE.Vector3();
		for (const [faceIndex, tri] of this.triangles()) {
			if (!ray.intersectTriangle(tri.a, tri.b, tri.c, false, at)) continue;
			const distance = ray.origin.distanceTo(at);
			if (!best || distance < best.distance) best = { point: at.clone(), distance, faceIndex };
		}
		return best;
	}
}

const round = v => Math.round(v * 1000) / 1000;
/** Resolves at once: a test's scene is drawn when it is built. */
const drawn = () => Promise.resolve();

/** The meshes an object's group draws (visible, layer 0, not a nested object), as propSources (ghost-set.js) takes them. */
function meshesOf(root) {
	const meshes = [];
	const walk = node => {
		if (!node.visible || node.userData?.beautyOnly) return;
		if (node.isMesh && !node.isInstancedMesh && node.layers.isEnabled(0) && node.geometry?.attributes?.position) meshes.push(node);
		for (const child of node.children) if (!child.userData?.sceneObjectId) walk(child);
	};
	for (const child of root.children) walk(child);
	return meshes;
}

/**
 * objectTops(root, { grid, band, minArea, max }) -> [{ y, x0, z0, x1, z1 }], largest first.
 * root: the object's group (its origin is the base pivot). The own frame is the group's place and turn without its
 * scale, so every number is in metres. A grid x grid lattice of rays falls on the footprint of the drawn meshes; the
 * heights of the first hits form bands `band` metres deep; a band is the bounding rectangle of its cells, kept when
 * its cells cover at least minArea square metres; at most max bands.
 */
export function objectTops(root, { grid = 9, band = 0.03, minArea = 0.02, max = 6 } = {}) {
	if (!root) return [];
	root.updateWorldMatrix(true, true);
	const meshes = meshesOf(root);
	if (!meshes.length) return [];
	const place = new THREE.Vector3(), turn = new THREE.Quaternion(), scale = new THREE.Vector3();
	root.matrixWorld.decompose(place, turn, scale);
	const own = new THREE.Matrix4().compose(place, turn, new THREE.Vector3(1, 1, 1)), toOwn = own.clone().invert();
	const box = new THREE.Box3(), part = new THREE.Box3(), m = new THREE.Matrix4();
	for (const mesh of meshes) {
		if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
		box.union(part.copy(mesh.geometry.boundingBox).applyMatrix4(m.multiplyMatrices(toOwn, mesh.matrixWorld)));
	}
	if (box.isEmpty()) return [];
	const cw = (box.max.x - box.min.x) / grid, cd = (box.max.z - box.min.z) / grid, down = new THREE.Vector3(0, -1, 0).applyQuaternion(turn);
	const ray = new THREE.Raycaster(), origin = new THREE.Vector3(), hits = [], hitOf = r => r.intersectObjects(meshes, false)[0];
	for (let i = 0; i < grid; i++) for (let k = 0; k < grid; k++) {
		const x = box.min.x + (i + 0.5) * cw, z = box.min.z + (k + 0.5) * cd;
		ray.set(origin.set(x, box.max.y + 1, z).applyMatrix4(own), down);
		const hit = hitOf(ray);
		if (hit) hits.push({ y: hit.point.applyMatrix4(toOwn).y, i, k });
	}
	hits.sort((a, b) => a.y - b.y);
	const bands = [];
	for (const h of hits) {
		const last = bands.at(-1);
		if (last && h.y - last.from <= band) last.cells.push(h); else bands.push({ from: h.y, cells: [h] });
	}
	return bands.map(b => {
		const is = b.cells.map(c => c.i), ks = b.cells.map(c => c.k);
		return { y: b.cells.reduce((s, c) => s + c.y, 0) / b.cells.length, area: b.cells.length * cw * cd,
			x0: box.min.x + Math.min(...is) * cw, x1: box.min.x + (Math.max(...is) + 1) * cw, z0: box.min.z + Math.min(...ks) * cd, z1: box.min.z + (Math.max(...ks) + 1) * cd };
	}).filter(b => b.area >= minArea).sort((a, b) => b.area - a.area).slice(0, max)
		.map(b => ({ y: round(b.y), x0: round(b.x0), z0: round(b.z0), x1: round(b.x1), z1: round(b.z1) }));
}


const AXES = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].map(a => new THREE.Vector3(...a));
const COLUMN = 0.05; // m: the column round a point that a surface under it is looked for in
const SPACING = 0.01, POINTS = 12000; // m between the points read on a surface; wider on one that would give more points than this

/** The meshes an object's group draws, as tops.js reads them, and a scatter's instanced meshes too. */
function gapMeshesOf(root) {
	const meshes = [];
	const walk = node => {
		if (!node.visible || node.userData?.beautyOnly) return;
		if (node.isMesh && node.layers.isEnabled(0) && node.geometry?.attributes?.position) meshes.push(node);
		for (const child of node.children) if (!child.userData?.sceneObjectId) walk(child);
	};
	for (const child of root.children) walk(child);
	return meshes;
}

/** One soup per drawn mesh (and instance), in the object's own frame; [] when nothing is drawn. */
function partsOf(root) {
	root.updateWorldMatrix(true, true);
	const place = new THREE.Vector3(), turn = new THREE.Quaternion(), scale = new THREE.Vector3();
	root.matrixWorld.decompose(place, turn, scale);
	const toOwn = new THREE.Matrix4().compose(place, turn, new THREE.Vector3(1, 1, 1)).invert(), m = new THREE.Matrix4(), one = new THREE.Matrix4();
	return gapMeshesOf(root).flatMap(mesh => Array.from({ length: mesh.isInstancedMesh ? mesh.count : 1 }, (_, k) => {
		m.multiplyMatrices(toOwn, mesh.matrixWorld);
		if (mesh.isInstancedMesh) { mesh.getMatrixAt(k, one); m.multiply(one); }
		const soup = mesh.geometry.index ? mesh.geometry.toNonIndexed() : mesh.geometry.clone(), geometry = new THREE.BufferGeometry();
		geometry.setAttribute("position", soup.getAttribute("position").clone().applyMatrix4(m));
		soup.dispose();
		return new Soup(geometry);
	}));
}

const q = new THREE.Vector3(), n = new THREE.Vector3(), tri = new THREE.Triangle(), ray = new THREE.Ray();
/** True when q lies inside the closed part: behind its nearest face and walled in on every axis (kernel/solid-kernel.js depth). */
function inside(bvh, hit) {
	tri.setFromAttributeAndIndices(bvh.geometry.getAttribute("position"), hit.faceIndex * 3, hit.faceIndex * 3 + 1, hit.faceIndex * 3 + 2).getNormal(n);
	if (n.dot(q.clone().sub(hit.point)) >= 0) return false;
	return AXES.every(axis => { ray.origin.copy(q); ray.direction.copy(axis); return Boolean(bvh.raycastFirst(ray, THREE.DoubleSide)); });
}
/** Signed distance (m) from p to the drawn parts: to the nearest surface outside, minus the depth inside the deepest part. */
function signed(parts, p) {
	q.set(p[0], p[1], p[2]);
	let near = Infinity, deep = 0;
	for (const bvh of parts) {
		const hit = bvh.closestPointToPoint(q);
		if (!hit) continue;
		if (inside(bvh, hit)) deep = Math.max(deep, hit.distance); else near = Math.min(near, hit.distance);
	}
	return deep > 0 ? -deep : near;
}
/** The drawn surface the point at [x, z], y up, rests on: the highest one under it (5 rays down in a COLUMN); where the point
 *  itself is inside a closed part, that part's top over it (a ray down from there would find its underside); null when
 *  there is none. */
function under(parts, [x, z, y]) {
	let top = -Infinity;
	for (const bvh of parts) {
		q.set(x, y, z);
		const near = bvh.closestPointToPoint(q);
		if (!near || !inside(bvh, near)) continue;
		ray.origin.set(x, y, z); ray.direction.set(0, 1, 0);
		const hit = bvh.raycastFirst(ray, THREE.DoubleSide);
		if (hit) top = Math.max(top, y + hit.distance);
	}
	if (Number.isFinite(top)) return round(top);
	for (const [dx, dz] of [[0, 0], [COLUMN, 0], [-COLUMN, 0], [0, COLUMN], [0, -COLUMN]]) for (const bvh of parts) {
		ray.origin.set(x + dx, y, z + dz); ray.direction.set(0, -1, 0);
		const hit = bvh.raycastFirst(ray, THREE.DoubleSide);
		if (hit) top = Math.max(top, y - hit.distance);
	}
	return Number.isFinite(top) ? round(top) : null;
}

/** Points spread over triangles (a soup of corners, 9 numbers each): on each a grid SPACING apart, wider (and of
 *  fewer triangles, spread over the soup) where that would be more than POINTS in all. */
function spreadOver(soup) {
	const out = [], n = soup.length / 9, step = Math.max(1, Math.ceil((n * 3) / POINTS)), tris = [];
	for (let t = 0; t < n; t += step) {
		const c = [0, 1, 2].map(i => [soup[t * 9 + i * 3], soup[t * 9 + i * 3 + 1], soup[t * 9 + i * 3 + 2]]);
		tris.push({ c, edge: Math.max(...[[0, 1], [1, 2], [2, 0]].map(([i, j]) => Math.hypot(c[i][0] - c[j][0], c[i][1] - c[j][1], c[i][2] - c[j][2]))) });
	}
	const rows = (edge, apart) => Math.max(1, Math.ceil(edge / apart)), count = apart => tris.reduce((sum, { edge }) => sum + ((rows(edge, apart) + 1) * (rows(edge, apart) + 2)) / 2, 0);
	let apart = SPACING;
	while (count(apart) > POINTS && apart < 1e3) apart *= 1.25;
	for (const { c: [a, b, d], edge } of tris) {
		const k = rows(edge, apart);
		for (let i = 0; i <= k; i++) for (let j = 0; i + j <= k; j++) out.push([0, 1, 2].map(x => (i / k) * a[x] + (j / k) * b[x] + (1 - (i + j) / k) * d[x]));
	}
	return out;
}
/** The gap between the drawn parts and closed solids [{ v, t }] (a body part, contacts.js), from the surface points
 *  of both: minus how deep the drawn surface is in a solid, at its deepest point; else 0 where a solid's surface is in
 *  a drawn part (the look is round the body part); else the least distance of either's points to the other's surface. */
function solidGap(parts, list) {
	const soups = list.map(({ v, t }) => t.flatMap(tri => tri.flatMap(i => v[i])));
	const solids = soups.map(soup => { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(soup, 3)); return new Soup(g); });
	let near = Infinity, sunk = 0, about = false;
	for (const p of spreadOver(parts.flatMap(bvh => Array.from(bvh.geometry.getAttribute("position").array)))) { const d = signed(solids, p); if (d < 0) sunk = Math.max(sunk, -d); else near = Math.min(near, d); }
	for (const p of spreadOver(soups.flat())) { const d = signed(parts, p); if (d < 0) about = true; else near = Math.min(near, d); }
	for (const bvh of solids) bvh.geometry.dispose();
	return round(sunk > 0 ? -sunk : about ? 0 : near);
}

/**
 * The live query contact_gaps: args { objects: [{ id, points: [[[x, y, z], ...], ...], columns: [[x, z, y], ...], solids:
 * [[{ v, t }, ...], ...] }] }, every point in the object's own frame -> { objects: [{ id, drawn, points: [[d, ...], ...],
 * columns: [top | null], solids: [g] }] }: d the signed distance of each point from the drawn surface (m; negative inside
 * a drawn part), top the drawn surface each column's point rests on (the highest under it; the top of the part it is
 * inside), g the gap of each list of closed solids (corners v, triangles t) from the drawn parts (solidGap). drawn false
 * (and no numbers) when the stage draws nothing of the object now.
 */
export function contactGaps(sceneOf) {
	const measure = (args = {}) => {
		const groups = new Map();
		sceneOf()?.traverse(node => { const id = node.userData?.sceneObjectId; if (typeof id === "string" && !node.userData.ghost && !groups.has(id)) groups.set(id, node); });
		const objects = (Array.isArray(args.objects) ? args.objects : []).map(entry => {
			const root = groups.get(entry?.id), parts = root ? partsOf(root) : [], known = new Map();
			if (!parts.length) return { id: entry?.id, drawn: false };
			const same = (key, measure) => (known.has(key) ? known : known.set(key, measure())).get(key); // a part that keeps its place on the object is measured once
			const out = { id: entry.id, drawn: true, points: (entry.points ?? []).map(list => list.map(p => round(signed(parts, p)))), columns: (entry.columns ?? []).map(c => under(parts, c)), ...(entry.solids ? { solids: entry.solids.map(list => same(JSON.stringify(list.map(solid => solid.v.map(p => p.map(round)))), () => solidGap(parts, list))) } : {}) };
			for (const bvh of parts) bvh.geometry.dispose();
			return out;
		});
		return { objects };
	};
	// drawn: true answers once the page has drawn its next frames (tops.js drawn): a change just made is measured as drawn
	return (args = {}) => (args?.drawn === true ? drawn().then(() => measure(args)) : measure(args));
}
