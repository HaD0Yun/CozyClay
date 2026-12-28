// What a press on the gizmo grabs, where it stands, and how far a ring turns under the pointer.
import assert from "node:assert/strict";
import * as THREE from "three";
import { gizmoOrigin, meantHandle, spinBasis } from "../src/object-gizmo-parts.js";

const X = new THREE.Vector3(1, 0, 0), Z = new THREE.Vector3(0, 0, 1), front = new THREE.Vector3(0, 0, -1), pivot = new THREE.Vector3(0, 1, 0);

const drawn = new THREE.Box3(new THREE.Vector3(2, 0, 2), new THREE.Vector3(4, 2, 4)), record = { id: "a", x: 0, y: 0, z: 0, height: 0 };
assert.deepEqual(gizmoOrigin(record, new THREE.Vector3(), () => drawn).toArray(), [3, 1, 3], "a module's object: where it is drawn");
assert.deepEqual(gizmoOrigin(record, new THREE.Vector3(), () => undefined).toArray(), [0, 0.25, 0]);

const depth = { axis: "z", dir: Z }, side = { axis: "x", dir: X }, centre = { axis: null, dir: null };
const under = (entries, mode) => meantHandle(entries, { direction: front }, mode);
assert.equal(under([depth, centre], "scale"), centre, "the knob that points at the camera does not hide the centre");
assert.equal(under([side, centre], "scale"), side);
assert.equal(under([depth], "move"), depth, "alone it can still be taken");
assert.equal(under([depth, side], "rotate"), depth, "a ring facing the camera is the easy one");

// Pull the pointer across the picture and read the angle as the drag does.
function turned(axis, from, to) {
	const { plane, origin, tangent, binormal } = spinBasis(axis, front, pivot, 0.5);
	const angle = at => {
		const hit = new THREE.Ray(new THREE.Vector3(...at, 5), front).intersectPlane(plane, new THREE.Vector3());
		assert.ok(hit, "the pointer meets the plane");
		const offset = hit.sub(origin);
		return Math.atan2(offset.dot(binormal), offset.dot(tangent)) * 180 / Math.PI;
	};
	return angle(to) - angle(from);
}
assert.ok(Math.abs(turned(Z, [0.5, 1], [0, 1.5]) - 90) < 1e-6, "a ring that faces the camera follows the pointer around it");
const across = turned(X, [0, 1], [0, 1.5]);
assert.ok(Math.abs(across + 45) < 1e-6, "a ring seen from its edge turns its near side along with the pointer: " + across);
console.log("PASS the gizmo stands on what is drawn, takes the handle that was meant and turns rings from every side");
