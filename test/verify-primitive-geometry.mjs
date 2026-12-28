#!/usr/bin/env node
import assert from "node:assert/strict";
import { Mesh, MeshStandardMaterial } from "three";
import { primitiveGeometry } from "../src/primitive-geometry.js";

const cube = primitiveGeometry("cube");
assert.ok(cube.isBufferGeometry);
assert.equal(primitiveGeometry("cube"), cube, "duplicate cubes share immutable geometry");
assert.equal(primitiveGeometry("unknown"), cube, "unknown kinds keep the cube fallback");
assert.notEqual(primitiveGeometry("sphere"), cube, "different primitive kinds keep distinct geometry");

const first = new Mesh(cube, new MeshStandardMaterial());
const second = new Mesh(cube, new MeshStandardMaterial());
first.position.set(2, 3, 4);
first.scale.set(2, 1, 0.5);
assert.equal(second.geometry, cube, "the second mesh reads the shared geometry");
assert.deepEqual(second.position.toArray(), [0, 0, 0], "mesh transforms stay isolated");
assert.deepEqual(second.scale.toArray(), [1, 1, 1], "mesh scales stay isolated");
const before = cube.attributes.position.array.slice();
first.updateMatrix();
assert.deepEqual([...cube.attributes.position.array], [...before], "per-instance transform does not mutate vertices");

first.material.color.set(0xff0000);
assert.notEqual(first.material, second.material, "materials remain independently mutable");
console.log("primitive geometry sharing and mutation isolation PASS");
