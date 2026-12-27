#!/usr/bin/env node
import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";

const source = createSource(({ THREE: T }) => {
	const scene = new T.Scene(), root = new T.Group();
	root.name = "static";
	root.add(new T.Mesh(new T.BoxGeometry(1, 1, 1)));
	scene.add(root);
	return { scene, frames: 240 };
});
const record = source.createDocument().scenes[0].objects[0];
const binding = source.instances.bindingFor(record);
const original = source.instances.instance(binding, record.id);
const duplicate = source.instances.instance(binding, `${record.id}-copy`);
original.mount();
duplicate.mount();
const originalRoot = original.content.children[0], duplicateRoot = duplicate.content.children[0];
for (const frame of [0, 1, 24, 120, 239, 24]) {
	source.seek(frame);
	assert.equal(originalRoot.position.x, 0);
	assert.equal(duplicateRoot.position.x, 0);
}
source.dispose();
console.log("PASS static source seeks retain duplicate transforms");
