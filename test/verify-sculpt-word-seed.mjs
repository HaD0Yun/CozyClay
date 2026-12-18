#!/usr/bin/env node
// Sculpt seeds may be words ("by the door") as well as whole numbers. A word
// draws one fixed pattern on every machine and in every saved project, so the
// numbers below are pinned: a change to how words are hashed would quietly
// rearrange every word-seeded scatter, jitter and surface, including the
// tutorial's beach cafe. Whole-number seeds keep their old patterns exactly.
// The part seed's own pinned numbers are the kernel's tests (cc-shape noise.rs); here the recipe reads and the
// tutorial's jitter go through the kernel's sculpt methods.
import assert from "node:assert/strict";
import fs from "node:fs";
import { expandSculptParts, normalizeSculptRecipe, repeatCopies } from "../src/kernel/sculpt-kernel.js";

let failures = 0;
async function check(name, fn) {
	try {
		await fn();
		console.log(`PASS ${name}`);
	} catch (error) {
		failures += 1;
		console.log(`FAIL ${name} - ${error.stack?.split("\n").slice(0, 3).join(" | ") ?? error.message}`);
	}
}
const seeded = (seed) => normalizeSculptRecipe({ parts: [{ id: "grass", shape: "scatter", size: [1, 0.2, 1], position: [0, 0, 0], item: "blade", count: 20, seed }] });

await check("a recipe reads a word seed trimmed, and refuses an empty or overlong one", () => {
	assert.equal(seeded("  by the door ").recipe.parts[0].seed, "by the door");
	assert.equal(seeded(42).recipe.parts[0].seed, 42);
	assert.match(seeded("   ").error, /whole number from 0 to 999999 or a word/);
	assert.match(seeded("x".repeat(61)).error, /1 to 60 characters/);
	assert.match(seeded(1.5).error, /whole number/);
	const result = normalizeSculptRecipe({ parts: [{ id: "grass", shape: "scatter", size: [1, 0.2, 1], position: [0, 0, 0], item: "blade", count: 20, seed: "by the door" }] });
	assert.equal(result.ok, true, result.error);
	assert.equal(result.recipe.parts[0].seed, "by the door");
});

await check("the tutorial's jars keep their pinned jitter", () => {
	const text = fs.readFileSync(new URL("../public/tutorial/cafe.cclayproject", import.meta.url), "utf8");
	const recipes = [];
	JSON.parse(text, (key, value) => {
		if (value && typeof value === "object" && Array.isArray(value.parts) && value.parts.some((part) => part.id === "jarsL")) recipes.push(value);
		return value;
	});
	assert.equal(recipes.length, 1);
	const result = normalizeSculptRecipe(recipes[0]);
	assert.equal(result.ok, true, result.error);
	const jars = expandSculptParts(result.recipe).find((part) => part.id === "jarsL");
	assert.equal(jars.repeat.jitter.seed, "jars on the left shelf");
	const copies = repeatCopies(jars).slice(0, 2).map((matrix) => Array.from(matrix.elements ?? matrix, (value) => Math.round(value * 1e6) / 1e6));
	assert.deepEqual(copies, [
		[1.217678,  0,  0,  0,  0,  1.217678,  0,  0,  0,  0,  1.217678,  0,  0,  0,  0,  1],
		[0.930206,  0,  0,  0,  0,  0.930206,  0,  0,  0,  0,  0.930206,  0,  0.13,  0,  0,  1]
	]);
});

if (failures) {
	console.log(`\nverify-sculpt-word-seed: ${failures} check(s) failed`);
	process.exit(1);
}
console.log("\nverify-sculpt-word-seed: all checks passed");
