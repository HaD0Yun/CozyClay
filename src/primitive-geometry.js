import { BoxGeometry, CapsuleGeometry, ConeGeometry, CylinderGeometry, PlaneGeometry, SphereGeometry } from "three";

// Primitive meshes differ by their transform and material, while their base
// shape is immutable. Keep one GPU-ready geometry per kind for every prop
// instance so duplicate/remove cycles only mount or unmount the mesh wrapper.
const BUILDERS = new Map([
	["cube", () => new BoxGeometry(1, 1, 1)],
	["sphere", () => new SphereGeometry(0.5, 72, 48)],
	["capsule", () => new CapsuleGeometry(0.35, 0.7, 16, 56)],
	["cylinder", () => new CylinderGeometry(0.5, 0.5, 1, 72)],
	["cone", () => new ConeGeometry(0.5, 1, 72)],
	["plane", () => new PlaneGeometry(2, 2)],
]);
const geometries = new Map();

export function primitiveGeometry(kind) {
	const key = BUILDERS.has(kind) ? kind : "cube";
	let geometry = geometries.get(key);
	if (!geometry) {
		geometry = BUILDERS.get(key)();
		geometries.set(key, geometry);
	}
	return geometry;
}
