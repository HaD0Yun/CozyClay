#!/usr/bin/env node
// Mesh props that carry a skeleton must clone through SkeletonUtils so each
// instance keeps its own bound bones; unskinned graphs keep the plain deep clone.
import { readFileSync } from "node:fs";
import * as THREE from "three";
import { cloneMeshGraph, graphHasSkinnedMesh } from "../src/mesh-graph-clone.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

const geometry = new THREE.BoxGeometry(1, 1, 1);
const plainGroup = new THREE.Group();
plainGroup.add(new THREE.Mesh(geometry, new THREE.MeshBasicMaterial()));
expect("unskinned graph has no skinned mesh", graphHasSkinnedMesh(plainGroup) === false);

const plainClone = cloneMeshGraph(plainGroup);
expect("unskinned clone is a new group", plainClone !== plainGroup && plainClone?.isGroup === true);
expect("unskinned clone has new children", plainClone.children[0] !== plainGroup.children[0]);
expect("unskinned clone shares geometry like clone(true)", plainClone.children[0]?.geometry === geometry);

const bone = new THREE.Bone();
bone.name = "root";
const skinned = new THREE.SkinnedMesh(geometry, new THREE.MeshBasicMaterial());
skinned.add(bone);
skinned.bind(new THREE.Skeleton([bone]));
const skinnedGroup = new THREE.Group();
skinnedGroup.add(skinned);
expect("skinned graph has a skinned mesh", graphHasSkinnedMesh(skinnedGroup) === true);

const skinnedClone = cloneMeshGraph(skinnedGroup);
expect("skinned clone is a new group", skinnedClone !== skinnedGroup);
const clonedSkinned = skinnedClone.children[0];
expect("skinned clone keeps a skinned mesh", clonedSkinned?.isSkinnedMesh === true);
expect(
	"skinned clone has its own skeleton (a plain deep clone would share the source bones)",
	clonedSkinned?.skeleton !== skinned.skeleton,
	`clone skeleton ${clonedSkinned?.skeleton ? "present" : "missing"}, source skeleton ${skinned.skeleton ? "present" : "missing"}`,
);

// instantiateMesh lives with the ImportedMesh renderer, split out of props.jsx.
const propsSource = readFileSync(new URL("../src/imported-mesh.jsx", import.meta.url), "utf8");
expect(
	"ImportedMesh instances clone through cloneMeshGraph",
	propsSource.includes("cloneMeshGraph(source)") && !/source\.clone\(true\)/.test(propsSource),
);

if (failures > 0) process.exit(1);
console.log("all mesh graph clone checks PASS");
