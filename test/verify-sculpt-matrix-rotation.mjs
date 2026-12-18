#!/usr/bin/env node
// Every sculpt rotation reaches one matrix maker (the kernel's cc-shape matrix.rs, through expandSculptParts).
// normalizeSculptRecipe refuses a rotation that is not [x, y, z], but a recipe that skipped it must still draw instead
// of failing at the window: a rotation that is not an array reads as no rotation.
import assert from "node:assert/strict";
import { expandSculptParts } from "../src/kernel/sculpt-kernel.js";

const part = (rotation) => ({ id: "body", shape: "box", size: [1, 1, 1], position: [1, 2, 3], ...(rotation === undefined ? {} : { rotation }), color: "#c8b8a0" });
const unrotated = expandSculptParts({ version: 1, parts: [part([0, 0, 0])] })[0].matrix;
for (const rotation of [{ x: 0, y: 90, z: 0 }, "0,90,0", null, undefined, 90]) {
	const label = JSON.stringify(rotation) ?? "undefined";
	let drawn;
	assert.doesNotThrow(() => { drawn = expandSculptParts({ version: 1, parts: [part(rotation)] }); }, `an un-normalized recipe with rotation ${label} expands`);
	assert.deepEqual(drawn[0].matrix, unrotated, `rotation ${label} reads as no rotation`);
}
console.log("PASS a recipe that skipped normalization expands, and a rotation that is not an array reads as no rotation");
console.log("verify-sculpt-matrix-rotation: all behavioral checks passed");
