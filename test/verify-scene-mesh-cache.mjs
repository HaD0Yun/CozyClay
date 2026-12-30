#!/usr/bin/env node
// The cache reads each kind of model file with three's own loader. An import measures the file by another way, so a
// loader that fails here leaves the grey placeholder in the scene and nothing else tells of it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Box3, Vector3 } from "three";
import { createMeshSceneCache } from "../src/scene-mesh-cache.js";

const types = { glb: "model/gltf-binary", obj: "model/obj", fbx: "model/fbx" };
const idOf = (ext) => "mesh-" + Buffer.from(ext.padEnd(16, "0")).toString("hex");
const cache = createMeshSceneCache({
	getRecord: async (id) => {
		const ext = Object.keys(types).find((name) => idOf(name) === id);
		return { id, type: types[ext], bytes: new Uint8Array(readFileSync(new URL("./fixtures/unit-cube." + ext, import.meta.url))) };
	},
});
for (const ext of Object.keys(types)) {
	const scene = await cache.loadMeshScene(idOf(ext));
	assert.ok(scene?.isObject3D, ext + " gives a scene graph");
	const size = new Box3().setFromObject(scene).getSize(new Vector3());
	assert.ok(size.x > 0 && size.y > 0 && size.z > 0, ext + " has a body");
	console.log("PASS " + ext + " is read into a graph with a body");
}
