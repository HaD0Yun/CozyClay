#!/usr/bin/env node
// src/lowvis/studio/first-hit.js answers what three.js raycaster.intersectObjects(meshes, false)[0] answers, hit for
// hit: the same mesh, the same distance and the same point, to the last bit, or no hit where three.js has none. Checked
// on made-up sculpts (every shape of the recipe, mirrored, repeated, turned parts), boxes, spheres, a mesh drawn from
// its back side, a mesh drawn from both sides, a non-indexed mesh, a partial draw range, a mesh with its own raycast,
// a mesh with a material per group, tilted groups and scaled groups, rays straight down (as objectTops casts them) and
// rays of other directions; and objectTops of the same groups against the same function over three.js's own raycast.
// Also where three.js's rounding decides: rays on the lines of a capsule's pole triangles, a mesh scaled flat.
import assert from "node:assert/strict";
import * as THREE from "three";
import { buildSculptGroup } from "../../src/sculpt-geometry.js";
import { normalizeSculptRecipe } from "../../src/sculpt-recipe.js";
import { firstHit } from "../../src/lowvis/studio/first-hit.js";
import { objectTops } from "../../src/lowvis/studio/tops.js";

let seed = 7;
const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const shapes = ["blob", "box", "cylinder", "torus", "lathe", "tube", "loft", "convex", "extrude", "frame"];
function recipe(n, k) {
	const parts = [{ id: "base", shape: "box", size: [0.8, 0.1, 0.8], position: [0, 0.05, 0], roundness: 0.3 }];
	for (let i = 1; i < n; i++) {
		const shape = shapes[(i + k) % shapes.length], p = { id: `p${i}`, shape, size: [0.05 + rand() * 0.3, 0.05 + rand() * 0.4, 0.05 + rand() * 0.3], position: [rand() - 0.5, 0.1 + rand() * 0.8, rand() - 0.5], rotation: [rand() * 60 - 30, rand() * 360, rand() * 40 - 20] };
		if (shape === "blob") Object.assign(p, { roundness: rand() * 0.6, detail: { amount: 0.5, scale: 6, seed: i } });
		if (shape === "lathe") p.profile = [[0.6, 0], [1, 0.3], [0.5, 0.7], [0.7, 1]];
		if (shape === "tube") Object.assign(p, { path: [[0, -0.5, 0], [0.2, 0, 0.1], [0, 0.5, 0]], thickness: 0.03 });
		if (shape === "loft") p.sections = [{ y: 0, w: 1, d: 1 }, { y: 1, w: 0.6, d: 0.7 }];
		if (shape === "convex") Object.assign(p, { seed: i + k, facetCount: 12 });
		if (shape === "extrude") p.outline = [[-0.5, -0.5], [0.5, -0.5], [0, 0.5]];
		if (shape === "frame") p.border = 0.02;
		if (i % 7 === 3) p.mirror = true;
		if (i % 11 === 5) p.repeat = { count: 4, step: [0.1, 0, 0], turn: [0, 30, 0] };
		parts.push(p);
	}
	return { version: 1, parts };
}
function meshesOf(root) { const out = []; root.traverse(node => { if (node.isMesh && node.geometry?.attributes?.position) out.push(node); }); return out; }
function same(a, b, what) {
	if (!a || !b) { assert.equal(Boolean(a), Boolean(b), `${what}: hit ${Boolean(a)} vs three.js ${Boolean(b)}`); return; }
	assert.equal(a.object, b.object, `${what}: another mesh`);
	assert.ok(Object.is(a.distance, b.distance), `${what}: distance ${a.distance} vs ${b.distance}`);
	for (const axis of ["x", "y", "z"]) assert.ok(Object.is(a.point[axis], b.point[axis]), `${what}: point.${axis} ${a.point[axis]} vs ${b.point[axis]}`);
}
// rays over the group's box from above (dir) and from random places in random directions
function check(root, label) {
	root.updateWorldMatrix(true, true);
	const meshes = meshesOf(root), box = new THREE.Box3().setFromObject(root), ray = new THREE.Raycaster();
	let rays = 0, hits = 0;
	for (const dir of [new THREE.Vector3(0, -1, 0).applyQuaternion(root.getWorldQuaternion(new THREE.Quaternion())), new THREE.Vector3(0, -1, 0), new THREE.Vector3(rand() - 0.5, -1, rand() - 0.5).normalize()]) {
		const hitOf = firstHit(meshes);
		for (let i = 0; i < 12; i++) for (let k = 0; k < 12; k++) {
			const x = box.min.x + (i + 0.5) * (box.max.x - box.min.x) / 12, z = box.min.z + (k + 0.5) * (box.max.z - box.min.z) / 12;
			ray.set(new THREE.Vector3(x, box.max.y + 1, z).addScaledVector(dir, -0.5), dir);
			const mine = hitOf(ray), theirs = ray.intersectObjects(meshes, false)[0];
			same(mine, theirs, `${label} ray ${i},${k}`); rays++; hits += theirs ? 1 : 0;
		}
	}
	// rays of changing directions through one firstHit: three.js raycasts those meshes itself
	const hitOf = firstHit(meshes);
	for (let n = 0; n < 60; n++) {
		const from = new THREE.Vector3(box.min.x + rand() * (box.max.x - box.min.x), box.max.y + 0.5, box.min.z + rand() * (box.max.z - box.min.z));
		ray.set(from, new THREE.Vector3(rand() - 0.5, -1, rand() - 0.5).normalize());
		const theirs = ray.intersectObjects(meshes, false)[0];
		same(hitOf(ray), theirs, `${label} free ray ${n}`); rays++; hits += theirs ? 1 : 0;
	}
	return { rays, hits };
}
// objectTops with three.js's own raycast (the function as it was) against objectTops now
function topsBefore(root, { grid = 9, band = 0.03, minArea = 0.02, max = 6 } = {}) {
	root.updateWorldMatrix(true, true);
	const meshes = []; const walk = node => { if (!node.visible || node.userData?.beautyOnly) return; if (node.isMesh && !node.isInstancedMesh && node.layers.isEnabled(0) && node.geometry?.attributes?.position) meshes.push(node); for (const child of node.children) if (!child.userData?.sceneObjectId) walk(child); };
	for (const child of root.children) walk(child);
	if (!meshes.length) return [];
	const place = new THREE.Vector3(), turn = new THREE.Quaternion(), scale = new THREE.Vector3();
	root.matrixWorld.decompose(place, turn, scale);
	const own = new THREE.Matrix4().compose(place, turn, new THREE.Vector3(1, 1, 1)), toOwn = own.clone().invert();
	const box = new THREE.Box3(), part = new THREE.Box3(), m = new THREE.Matrix4();
	for (const mesh of meshes) { if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox(); box.union(part.copy(mesh.geometry.boundingBox).applyMatrix4(m.multiplyMatrices(toOwn, mesh.matrixWorld))); }
	if (box.isEmpty()) return [];
	const cw = (box.max.x - box.min.x) / grid, cd = (box.max.z - box.min.z) / grid, down = new THREE.Vector3(0, -1, 0).applyQuaternion(turn);
	const ray = new THREE.Raycaster(), origin = new THREE.Vector3(), hits = [];
	for (let i = 0; i < grid; i++) for (let k = 0; k < grid; k++) { const x = box.min.x + (i + 0.5) * cw, z = box.min.z + (k + 0.5) * cd; ray.set(origin.set(x, box.max.y + 1, z).applyMatrix4(own), down); const hit = ray.intersectObjects(meshes, false)[0]; if (hit) hits.push({ y: hit.point.applyMatrix4(toOwn).y, i, k }); }
	hits.sort((a, b) => a.y - b.y);
	const bands = [];
	for (const h of hits) { const last = bands.at(-1); if (last && h.y - last.from <= band) last.cells.push(h); else bands.push({ from: h.y, cells: [h] }); }
	const round = v => Math.round(v * 1000) / 1000;
	return bands.map(b => { const is = b.cells.map(c => c.i), ks = b.cells.map(c => c.k); return { y: b.cells.reduce((s, c) => s + c.y, 0) / b.cells.length, area: b.cells.length * cw * cd, x0: box.min.x + Math.min(...is) * cw, x1: box.min.x + (Math.max(...is) + 1) * cw, z0: box.min.z + Math.min(...ks) * cd, z1: box.min.z + (Math.max(...ks) + 1) * cd }; })
		.filter(b => b.area >= minArea).sort((a, b) => b.area - a.area).slice(0, max).map(b => ({ y: round(b.y), x0: round(b.x0), z0: round(b.z0), x1: round(b.x1), z1: round(b.z1) }));
}
const placed = (inner, { at = [0, 0, 0], rot = [0, 0, 0], scale = [1, 1, 1] } = {}) => { const g = new THREE.Group(); g.add(inner); g.position.set(...at); g.rotation.set(...rot.map(d => d * Math.PI / 180)); g.scale.set(...scale); return g; };

let rays = 0, hits = 0, groups = 0;
const tally = r => { rays += r.rays; hits += r.hits; groups++; };
for (const [n, k] of [[12, 0], [20, 1], [30, 2], [40, 3]]) for (const place of [{}, { at: [2, 0, -1], rot: [0, 37, 0] }, { at: [-1, 0.4, 3], rot: [12, -70, 5], scale: [1.3, 0.8, 1.1] }]) {
	// a part the recipe rules refuse is left out, as the Studio leaves it out
	const asked = recipe(n, k); let made = normalizeSculptRecipe(asked);
	while (!made.ok && Number.isInteger(made.partIndex)) { asked.parts.splice(made.partIndex, 1); made = normalizeSculptRecipe(asked); }
	assert.ok(made.ok && made.recipe.parts.length >= n / 2, JSON.stringify(made).slice(0, 300));
	const root = placed(buildSculptGroup(made.recipe), place);
	tally(check(root, `sculpt ${n} parts ${JSON.stringify(place)}`));
	assert.deepEqual(objectTops(root), topsBefore(root), `objectTops of the ${n}-part sculpt ${JSON.stringify(place)}`);
}
// plain meshes and the cases three.js raycasts differently
const odd = new THREE.Group();
const add = (geometry, material, at, rot = [0, 0, 0]) => { const m = new THREE.Mesh(geometry, material); m.position.set(...at); m.rotation.set(...rot); odd.add(m); return m; };
add(new THREE.BoxGeometry(1, 0.5, 1), new THREE.MeshBasicMaterial(), [0, 0.25, 0]);
add(new THREE.SphereGeometry(0.3, 24, 16), new THREE.MeshBasicMaterial({ side: THREE.BackSide }), [0.3, 0.8, 0.2]);
add(new THREE.TorusGeometry(0.3, 0.08, 12, 32), new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }), [-0.3, 0.7, -0.2], [1.2, 0.3, 0]);
add(new THREE.BoxGeometry(0.4, 0.2, 0.4).toNonIndexed(), new THREE.MeshBasicMaterial(), [0, 1.1, 0], [0.2, 0.4, 0.1]);
const ranged = add(new THREE.CylinderGeometry(0.2, 0.3, 0.6, 20), new THREE.MeshBasicMaterial(), [0.4, 0.3, -0.4]); ranged.geometry.setDrawRange(30, 120);
const grouped = add(new THREE.BoxGeometry(0.3, 0.3, 0.3), [0, 1, 2, 3, 4, 5].map(() => new THREE.MeshBasicMaterial()), [-0.4, 1.3, 0.3]);
assert.ok(Array.isArray(grouped.material));
const own = add(new THREE.BoxGeometry(0.2, 0.2, 0.2), new THREE.MeshBasicMaterial(), [0.1, 1.6, 0.1]); own.raycast = function (raycaster, list) { THREE.Mesh.prototype.raycast.call(this, raycaster, list); };
const coplanar = add(new THREE.PlaneGeometry(0.5, 0.5), new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }), [0, 0.5, 0], [-Math.PI / 2, 0, 0]); void coplanar;
for (const place of [{}, { at: [1, 0, 1], rot: [0, 90, 0] }, { at: [0, 0, 0], rot: [25, 10, -15], scale: [2, 0.5, 1] }]) {
	const root = placed(odd, place);
	tally(check(root, `plain meshes ${JSON.stringify(place)}`));
	assert.deepEqual(objectTops(root), topsBefore(root), `objectTops of the plain meshes ${JSON.stringify(place)}`);
	root.remove(odd);
}
// Where three.js's own rounding decides: a capsule's pole triangles have no area, and three.js "crosses" one from any
// ray whose foot is on the line its shadow lies on (far from the pole); a mesh scaled flat has no inverse, and three.js
// then answers a hit without a place for every triangle. The first hit is three.js's there too.
{
	// one such triangle by its exact numbers (a pole triangle of CapsuleGeometry(0.3, 0.6, 4, 8)) in one mesh with a floor
	// under it: the ray falls beside the triangle, on the far side of the pole, and three.js answers the pole's height
	const pole = new THREE.BufferGeometry();
	pole.setAttribute("position", new THREE.Float32BufferAttribute([
		0.0811794176697731, 0.5771638751029968, 0.0811794176697731, 1.2989341236012077e-17, 0.6000000238418579, 1.2989341236012077e-17, -1.1248197995487964e-33, 0.6000000238418579, 1.8369702788777518e-17,
		-0.5, 0, -0.5, -0.5, 0, 0.5, 0.5, 0, 0.5, -0.5, 0, -0.5, 0.5, 0, 0.5, 0.5, 0, -0.5], 3));
	const sliver = new THREE.Mesh(pole, new THREE.MeshBasicMaterial()); sliver.updateWorldMatrix(true, true);
	const ray = new THREE.Raycaster(new THREE.Vector3(-0.09677419739384804, 1.600000023841858, -0.09677419739384804), new THREE.Vector3(0, -1, 0));
	const theirs = ray.intersectObjects([sliver], false)[0];
	assert.equal(theirs.point.y, 0.6000000238418579, "three.js answers the triangle of no area first, from a foot outside its shadow, not the floor: the case is reached");
	same(firstHit([sliver])(ray), theirs, "the pole triangle by its numbers");
	let lined = 0;
	for (const [radial, lattice] of [[16, 9], [16, 18], [8, 31], [12, 31], [20, 18]]) for (const side of [THREE.FrontSide, THREE.DoubleSide]) {
		const capsule = new THREE.Mesh(new THREE.CapsuleGeometry(0.3, 0.6, 4, radial), new THREE.MeshBasicMaterial({ side })), root = new THREE.Group();
		root.add(capsule); root.updateWorldMatrix(true, true);
		const box = new THREE.Box3().setFromObject(root), hitOf = firstHit([capsule]), down = new THREE.Vector3(0, -1, 0);
		for (let i = 0; i < lattice; i++) for (let k = 0; k < lattice; k++) {
			ray.set(new THREE.Vector3(box.min.x + (i + 0.5) * (box.max.x - box.min.x) / lattice, box.max.y + 1, box.min.z + (k + 0.5) * (box.max.z - box.min.z) / lattice), down);
			same(hitOf(ray), ray.intersectObjects([capsule], false)[0], `capsule of ${radial} sides, lattice ${lattice}, ray ${i},${k}`); lined++;
		}
		assert.deepEqual(objectTops(root, { grid: lattice, minArea: 0, max: 50 }), topsBefore(root, { grid: lattice, minArea: 0, max: 50 }), `objectTops of the capsule of ${radial} sides, lattice ${lattice}`);
	}
	const flat = new THREE.Group(), squashed = new THREE.Mesh(new THREE.BoxGeometry(0.4, 0.4, 0.4), new THREE.MeshBasicMaterial()), under = new THREE.Mesh(new THREE.BoxGeometry(1, 0.2, 1), new THREE.MeshBasicMaterial());
	squashed.position.set(0.1, 0.5, 0); squashed.scale.set(1, 0, 1); flat.add(squashed, under);
	tally(check(flat, "a mesh scaled flat over a box"));
	assert.equal(JSON.stringify(objectTops(flat)), JSON.stringify(topsBefore(flat)), "objectTops of the flat mesh over a box");
	console.log(`ok a pole triangle three.js crosses by rounding, capsules (${lined} rays) and a mesh scaled flat: the same first hit`);
}
assert.ok(hits > rays / 4, `most rays hit something (${hits} of ${rays})`);
console.log(`ok ${groups} groups, ${rays} rays (${hits} hits): every first hit is three.js's, to the last bit; objectTops unchanged`);
console.log("PASS verify-first-hit");
