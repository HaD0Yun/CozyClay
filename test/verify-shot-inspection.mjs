import assert from "node:assert/strict";
import * as T from "three";
import { shotInspector } from "../src/scene-node/shot-inspection.js";

const scene = new T.Scene();
const root = new T.Group();
const child = new T.Group();
child.name = "child";
const geometry = new T.BoxGeometry(1, 1, 1);
const rootMesh = new T.Mesh(geometry, new T.MeshBasicMaterial());
const childMesh = new T.Mesh(geometry, new T.MeshBasicMaterial());
child.position.x = 2;
root.add(rootMesh, child);
child.add(childMesh);
scene.add(root);
scene.updateMatrixWorld(true);

let boundsComputes = 0;
const computeBoundingBox = geometry.computeBoundingBox.bind(geometry);
geometry.computeBoundingBox = () => {
	boundsComputes += 1;
	return computeBoundingBox();
};
geometry.attributes.position.needsUpdate = true;

const camera = new T.PerspectiveCamera(45, 1, .1, 100);
camera.position.z = 10;
camera.updateMatrixWorld(true);
const id = "three-Root";
const measure = shotInspector({
	sceneObjects: [{ id, name: "Root", hidden: false }],
	source: {
		identities: { roots: [{ id, name: "Root" }] },
		instances: { rootFor: value => value === id ? root : null },
	},
}, ["Root", "Root/child"]);
const result = measure(scene, camera);
assert.deepEqual(result.objects[0].size, [3, 1, 1]);
assert.deepEqual(result.objects[0].center, [1, 0, 0]);
assert.deepEqual(result.objects[1].size, [1, 1, 1]);
assert.deepEqual(result.objects[1].center, [2, 0, 0]);
assert.equal(boundsComputes, 1, "shared geometry bounds are computed once for nested inspections");
assert.equal(result.objects[0].depth, 10);
assert.equal(result.objects[1].depth, 10);
assert.deepEqual(result.objects[0].screen, [0.6207, 0.5]);
assert.deepEqual(result.objects[1].screen, [0.7414, 0.5]);
assert.equal(result.objects[0].centerInFrame, true);
assert.equal(result.objects[1].centerInFrame, true);
console.log("PASS nested capture inspection shares one bounds traversal and preserves projection measurements");
