#!/usr/bin/env node
import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";

const source = createSource(({ THREE: T, contactShadow }) => {
	const scene = new T.Scene(), root = new T.Group();
	root.name = "static";
	root.add(new T.Mesh(new T.BoxGeometry(1, 1, 1)));
	scene.add(root);
	contactShadow(root);
	return { scene, frames: 240 };
});
const record = source.createDocument().scenes[0].objects[0];
const binding = source.instances.bindingFor(record);
const original = source.instances.instance(binding, record.id);
const duplicate = source.instances.instance(binding, `${record.id}-copy`);
original.mount();
duplicate.mount();
const originalRoot = original.content.children[0], duplicateRoot = duplicate.content.children[0];
const shadowState = () => {
	const state = [];
	originalRoot.traverse(node => { if (node.isInstancedMesh) state.push([node.count, node.visible]); });
	return state;
};
for (const frame of [0, 1, 24, 120, 239, 24]) {
	source.seek(frame);
	assert.equal(originalRoot.position.x, 0);
	assert.equal(duplicateRoot.position.x, 0);
	assert.deepEqual(shadowState(), [[1, true]]);
}
source.dispose();
console.log("PASS static source seeks retain duplicate transforms and contact shadows");
