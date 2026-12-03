// The pen drawing itself, beside what it points at (annotate-hits.js): the
// stroke laid on the surface it was drawn on and measured there. The surface
// is the one most of the stroke's samples hit (the floor, or one face of an
// object or the set); each sample's view ray is cut with that surface's
// plane, so the outline keeps the drawn shape whatever the camera. Sizes are
// metres along the surface's two axes: x and z on the floor or any face
// that looks up or down, across and up on an upright face. Nothing here
// names what the shape is; the model reads it.
import * as THREE from "three";
import { simplifyStroke } from "./route-sketch.js";

export const OUTLINE_MAX = 32; // outline points a drawing carries
const FLAT = 0.7; // a face whose normal is this close to vertical is measured in x and z
const GRAZING = 0.05; // a view ray this close to parallel with the surface keeps its own hit point
const round = (value) => Math.round(value * 100) / 100;
const roundPoint = (p) => ({ x: round(p.x), y: round(p.y), z: round(p.z) });
const vec = (p) => new THREE.Vector3(p.x, p.y, p.z);
const surfaceKey = ({ hit }) => `${hit.type}:${hit.id}:${hit.face ?? ""}`;

function mainSurface(samples) {
	const counts = new Map();
	for (const sample of samples) counts.set(surfaceKey(sample), (counts.get(surfaceKey(sample)) ?? 0) + 1);
	const key = [...counts].sort((a, b) => b[1] - a[1])[0][0];
	return samples.filter((sample) => surfaceKey(sample) === key);
}

/** The plane of the samples on one surface: through their mean point, along their mean normal (the view, for a body). */
function planeOf(on) {
	const origin = new THREE.Vector3(), normal = new THREE.Vector3();
	for (const sample of on) {
		origin.add(vec(sample.point));
		if (sample.normal) normal.add(vec(sample.normal));
		else if (sample.ray) normal.sub(vec(sample.ray.direction));
	}
	origin.divideScalar(on.length);
	if (normal.lengthSq() < 1e-9) normal.set(0, 1, 0);
	normal.normalize();
	if (on[0].hit.type === "floor") { origin.y = 0; normal.set(0, 1, 0); }
	return { origin, normal };
}

/** In the plane of `normal`: `axis` with its part along the normal (and along `away`, when given) taken out. */
function inPlane(axis, normal, away) {
	const out = axis.clone().addScaledVector(normal, -axis.dot(normal));
	if (away) out.addScaledVector(away, -out.dot(away));
	return out.normalize();
}

/** The surface's two axes: x and z laid into a face that looks up or down (tilted too), across and up on an upright one. */
function axesOf(normal) {
	if (Math.abs(normal.y) >= FLAT) {
		const u = inPlane(new THREE.Vector3(1, 0, 0), normal);
		return { names: ["x", "z"], u, v: inPlane(new THREE.Vector3(0, 0, 1), normal, u), upright: false };
	}
	const u = new THREE.Vector3(0, 1, 0).cross(normal).normalize(), v = normal.clone().cross(u).normalize();
	return { names: ["across", "up"], u, v, upright: true };
}

function laid(sample, { origin, normal }) {
	const point = vec(sample.point);
	if (sample.ray) {
		const direction = vec(sample.ray.direction).normalize(), facing = direction.dot(normal);
		if (Math.abs(facing) > GRAZING) {
			const t = origin.clone().sub(vec(sample.ray.origin)).dot(normal) / facing;
			if (t > 0) return vec(sample.ray.origin).addScaledVector(direction, t);
		}
	}
	return point.addScaledVector(normal, -point.clone().sub(origin).dot(normal));
}

/**
 * The drawing of a finished pen stroke. samples: [{ point, hit, normal?, ray? }] in drawing order (hit as
 * annotate-hits.js names it; normal the hit face's world normal; ray the view ray { origin, direction }).
 * Returns { surface, closed, anchor, extent_m, area_m2?, axes?, outline } or null for fewer than 2 samples.
 */
export function readDrawing(samples, { closed = false } = {}) {
	if (!samples?.length || samples.length < 2) return null;
	const on = mainSurface(samples), plane = planeOf(on), axes = axesOf(plane.normal);
	const flat = samples.map((sample) => { const p = laid(sample, plane).sub(plane.origin); return { x: p.dot(axes.u), z: p.dot(axes.v) }; });
	const us = flat.map((p) => p.x), vs = flat.map((p) => p.z);
	const box = { u0: Math.min(...us), u1: Math.max(...us), v0: Math.min(...vs), v1: Math.max(...vs) };
	const world = (p) => plane.origin.clone().addScaledVector(axes.u, p.x).addScaledVector(axes.v, p.z);
	const span = Math.max(box.u1 - box.u0, box.v1 - box.v0), ring = closed ? [...flat, flat[0]] : flat;
	const outline = simplifyStroke(ring, OUTLINE_MAX, Math.max(0.005, span * 0.01)).map((p) => roundPoint(world(p)));
	const { hit } = on[0], n = plane.normal;
	const drawing = {
		surface: { type: hit.type, id: hit.id ?? null, ...(hit.face ? { face: hit.face } : {}), normal: [round(n.x), round(n.y), round(n.z)] },
		closed, anchor: roundPoint(world({ x: (box.u0 + box.u1) / 2, z: (box.v0 + box.v1) / 2 })),
		extent_m: { [axes.names[0]]: round(box.u1 - box.u0), [axes.names[1]]: round(box.v1 - box.v0) },
	};
	if (closed) {
		let twice = 0;
		for (let i = 0; i < flat.length; i += 1) { const a = flat[i], b = flat[(i + 1) % flat.length]; twice += a.x * b.z - b.x * a.z; }
		drawing.area_m2 = round(Math.abs(twice) / 2);
	}
	if (axes.upright) drawing.axes = { across: [round(axes.u.x), round(axes.u.y), round(axes.u.z)], up: [round(axes.v.x), round(axes.v.y), round(axes.v.z)] };
	drawing.outline = outline;
	return drawing;
}
