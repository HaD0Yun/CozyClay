/**
 * Sculpt geometry: a normalized recipe (sculpt-recipe.js) becomes a three.js
 * Group of clay meshes, one per drawn part, each named by its part id.
 *
 * The meshes are made by the kernel's shape maker (native/kernel crate cc-shape, through the viewport module's
 * `shape.group` and `shape.part`, cc-viewport src/shape.rs; the arrays come as one block of bytes, `shape_bytes`): every part's geometry, its surface detail, its solid
 * cuts, a gradient's vertex colours, a scatter's instances and tints, and a repeat's copies. This file only turns
 * those arrays into three.js objects with the caller's look (material-look.js), for the page's picture rig, its
 * captures and the drawn-shape measures. Every shape stays inside its declared size, so the record's measured box
 * (sculptStandingBox) never lies.
 */

import * as THREE from "three";
import { expandSculptParts } from "./sculpt-recipe.js";
import { lookMaterial } from "./material-look.js";
import { loadViewWasm } from "./kernel/view-wasm.js";
import { shape_bytes as shapeBytes } from "./kernel/viewport/cc_viewport.js";

/** The word a sculpt group carries (`userData.madeBy`): its meshes were made by the kernel's shape maker. */
export const SHAPE_SIGN = "kernel-shape-cc-shape";

// The viewport module the page loads for its kernel view; Node reads it from disk. A module that cannot load makes
// every build throw with its reason (the page's viewport cannot draw without it either).
const viewport = await loadViewWasm().catch((error) => ({ failed: error }));

/** A `shape.*` answer and the block of bytes its arrays are in. */
function kernelShape(method, params) {
	if (viewport.failed) throw new Error(`the shape maker did not load: ${viewport.failed?.message ?? viewport.failed}`);
	const response = viewport.call({ method, params });
	if (!response?.ok) throw new Error(response?.error?.message ?? "the shape maker gave no answer");
	return { result: response.result, bytes: shapeBytes() };
}

/** An array of the answer (`[byte offset, count]`) as a typed array of `Type`, copied out of the block. */
const arrayOf = (bytes, [at, count], Type) => new Type(bytes.buffer.slice(bytes.byteOffset + at, bytes.byteOffset + at + count * Type.BYTES_PER_ELEMENT));

/** Numbers of the JSON answer: JSON has no NaN, so the kernel writes a NaN (a recipe that skipped normalizing) as null. */
const numbers = (values) => values.map((value) => value ?? NaN);

function geometryOf(data, bytes) {
	const geometry = new THREE.BufferGeometry();
	for (const { name, size, normalized, array } of data.attributes) geometry.setAttribute(name, new THREE.BufferAttribute(arrayOf(bytes, array, Float32Array), size, normalized));
	if (data.index !== null) geometry.setIndex(new THREE.BufferAttribute(arrayOf(bytes, data.index, Uint32Array), 1));
	for (const [start, count, materialIndex] of data.groups) geometry.addGroup(start, count, materialIndex);
	geometry.setDrawRange(data.drawRange[0], data.drawRange[1] ?? Infinity);
	return geometry;
}

/** The part's geometry, with its surface `detail` applied. */
export function sculptPartGeometry(part) {
	const { result, bytes } = kernelShape("shape.part", { part });
	return geometryOf(result.geometry, bytes);
}

/**
 * The drawable object for a normalized recipe. `materialFor(part)` lets the
 * caller decide the look (auto-colour, depth rank); the default is the part's
 * own preset (material-look.js), clay when it names none, with the part's
 * gradient and a scatter's per-item tint. Meshes (a scatter's InstancedMesh
 * too) carry their part id as the name and as `userData.sculptPart`, so a
 * capture or a raycast can say which part it hit. Glass casts no shadow: light
 * passes through it.
 */
export function buildSculptGroup(recipe, { materialFor } = {}) {
	const group = new THREE.Group();
	group.userData.sculpt = true;
	group.userData.madeBy = SHAPE_SIGN;
	// The kernel answers the drawn parts in recipe order, each by its part id. The parts are read first, as the JS
	// did, so a recipe they cannot be read from throws before any warning.
	const parts = new Map();
	for (const part of expandSculptParts(recipe)) if (!part.op && !parts.has(part.id)) parts.set(part.id, part);
	const { result: { meshes, warnings }, bytes } = kernelShape("shape.group", { recipe, flat: Boolean(materialFor) });
	for (const line of warnings) console.warn(line);
	for (const data of meshes) {
		const part = parts.get(data.name);
		const material = materialFor ? materialFor(part) : lookMaterial(part);
		const geometry = geometryOf(data.geometry, bytes);
		let mesh;
		if (data.instanced) {
			const { count, matrix, color, box } = data.instances;
			mesh = new THREE.InstancedMesh(geometry, material, count);
			mesh.instanceMatrix.array.set(arrayOf(bytes, matrix, Float32Array));
			mesh.instanceMatrix.needsUpdate = true;
			if (color !== null) mesh.instanceColor = new THREE.InstancedBufferAttribute(arrayOf(bytes, color, Float32Array), 3);
			// The fitted outline, not three's box-of-boxes (which turns each item's box and overshoots size).
			mesh.boundingBox = new THREE.Box3(new THREE.Vector3(...numbers(box[0])), new THREE.Vector3(...numbers(box[1])));
			mesh.boundingSphere = mesh.boundingBox.getBoundingSphere(new THREE.Sphere());
		} else {
			mesh = new THREE.Mesh(geometry, material);
		}
		// Gradients and scatter tints belong to the shaded look: the colour lives in the vertex or instance colours,
		// so the material's own colour goes white. A flat display mode (materialFor) ignores them.
		if (!materialFor && (part.gradient || data.instanced)) {
			for (const each of [mesh.material].flat()) {
				each.color?.set(0xffffff);
				each.vertexColors = data.vertexColors;
				each.needsUpdate = true;
			}
		}
		mesh.name = data.name;
		mesh.userData.sculptPart = data.name;
		mesh.position.fromArray(numbers(data.position));
		mesh.quaternion.fromArray(numbers(data.quaternion));
		mesh.scale.fromArray(numbers(data.scale));
		mesh.castShadow = !(material.transmission > 0);
		mesh.receiveShadow = data.receiveShadow;
		group.add(mesh);
	}
	return group;
}

/** Frees what buildSculptGroup allocated. Materials are disposed too, because
 * buildSculptGroup (or the caller's materialFor) minted one per part; a
 * scatter's instance buffers go with its InstancedMesh. The preset pattern
 * textures they sample are shared and stay. */
export function disposeSculptGroup(group) {
	group?.traverse((node) => {
		if (!node.isMesh) return;
		node.geometry.dispose();
		if (node.isInstancedMesh) node.dispose();
		const materials = Array.isArray(node.material) ? node.material : [node.material];
		for (const material of materials) material.dispose();
	});
}
