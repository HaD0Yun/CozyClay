// #1429: a screen-space Line2 hit by a raycaster with no camera must not throw.
import assert from "node:assert/strict";
import * as THREE from "three";
import { Line2, LineGeometry, LineMaterial } from "three-stdlib";
import { installLine2RaycastGuard } from "../src/line2-raycast-guard.js";

function scene(worldUnits) {
	const geometry = new LineGeometry();
	geometry.setPositions([-1, 0, 0, 1, 0, 0]);
	const line = new Line2(geometry, new LineMaterial({ linewidth: 2, worldUnits }));
	line.computeLineDistances();
	const group = new THREE.Group();
	group.add(line);
	group.updateMatrixWorld(true);
	return group;
}
const aimed = () => new THREE.Raycaster(new THREE.Vector3(0, 0, 5), new THREE.Vector3(0, 0, -1));

// Baseline: unguarded three-stdlib throws (the app:error TypeError).
const quiet = console.error;
console.error = () => {};
try {
	assert.throws(() => aimed().intersectObject(scene(false), true), TypeError);
	installLine2RaycastGuard();
	installLine2RaycastGuard(); // idempotent
	assert.deepEqual(aimed().intersectObject(scene(false), true), [], "no camera, screen-space: no hit, no throw");
} finally {
	console.error = quiet;
}

// With a camera the original raycast still runs and hits.
const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100);
camera.position.set(0, 0, 5);
camera.updateMatrixWorld(true);
const withCamera = new THREE.Raycaster();
withCamera.setFromCamera(new THREE.Vector2(0, 0), camera);
const line = scene(false);
line.children[0].material.resolution.set(800, 800);
assert.equal(withCamera.intersectObject(line, true).length > 0, true, "camera-aimed ray still hits the line");

// World-unit lines never needed a camera and still hit without one.
assert.equal(aimed().intersectObject(scene(true), true).length > 0, true, "worldUnits line hits without a camera");
console.log("line2 raycast guard: ok");
