#!/usr/bin/env node
import assert from "node:assert/strict";
import * as THREE from "three";
import { createSource } from "../src/scene-node/source.js";

function factory(withFrame = false) {
	return ({ THREE: T }) => {
		const scene = new T.Scene();
		const root = new T.Group();
		root.name = "static-root";
		root.position.x = 2;
		const child = new T.Group();
		child.position.x = 3;
		root.add(child);
		scene.add(root);
		return { scene, camera: new T.PerspectiveCamera(), frames: 4, ...(withFrame ? { frame: f => { root.position.x = 2 + f; } } : {}) };
	};
}

const source = createSource(factory());
const row = source.createDocument().scenes[0].objects[0];
const binding = source.instances.bindingFor(row);
const entry = source.instances.instance(binding, row.id);
const scene = new THREE.Scene();
const parent = new THREE.Group();
parent.position.x = 4;
const holder = new THREE.Group();
parent.add(holder);
scene.add(parent);
holder.add(entry.content);
entry.mount(holder);
scene.updateMatrixWorld(true);
const root = entry.content.children[0];
const child = root.children[0];
assert.equal(root.userData.staticWorldFrozen, true);
assert.equal(root.matrixWorldAutoUpdate, false);
const frozen = child.matrixWorld.elements[12];
scene.updateMatrixWorld(true);
assert.equal(child.matrixWorld.elements[12], frozen);
parent.position.x = 10;
source.instances.syncWorld(true);
assert.equal(child.matrixWorld.elements[12], frozen + 6);
child.position.x = 5;
entry.follow(null);
assert.equal(child.matrixWorld.elements[12], frozen + 8);
source.dispose();


const hooked = createSource(({ THREE: T }) => {
	const scene = new T.Scene();
	const root = new T.Group();
	root.name = "camera-dependent";
	root.onBeforeRender = () => {};
	scene.add(root);
	return { scene, camera: new T.PerspectiveCamera(), frames: 4 };
});
const hookedRow = hooked.createDocument().scenes[0].objects[0];
const hookedBinding = hooked.instances.bindingFor(hookedRow);
const hookedEntry = hooked.instances.instance(hookedBinding, hookedRow.id);
assert.equal(hookedEntry.content.children[0].userData.staticWorldFrozen, undefined);
hooked.dispose();

const animated = createSource(factory(true));
const animatedRow = animated.createDocument().scenes[0].objects[0];
const animatedBinding = animated.instances.bindingFor(animatedRow);
const animatedEntry = animated.instances.instance(animatedBinding, animatedRow.id);
assert.ok(animatedEntry.content.children[0].userData.staticWorldFrozen !== true);
const animatedHolder = new THREE.Group();
const animatedScene = new THREE.Scene();
animatedScene.add(animatedHolder);
animatedHolder.add(animatedEntry.content);
animatedEntry.mount(animatedHolder);
animated.seek(1);
animatedScene.updateMatrixWorld(true);
assert.equal(animatedEntry.content.children[0].position.x, 3);
animated.dispose();
console.log("PASS static roots freeze world updates and refresh on parent or local edits");
