#!/usr/bin/env node
// Sculpt seeds may be words ("by the door") as well as whole numbers. A word
// draws one fixed pattern on every machine and in every saved project, so the
// numbers below are pinned: a change to how words are hashed would quietly
// rearrange every word-seeded scatter, jitter and surface, including the
// tutorial's beach cafe. Whole-number seeds keep their old patterns exactly.
import assert from "node:assert/strict";
import fs from "node:fs";
import { expandSculptParts, normalizeSculptRecipe } from "../src/sculpt-recipe.js";
import { partSeed } from "../src/sculpt-noise.js";
import { readSeed } from "../src/sculpt-recipe-read.js";
import { repeatCopies } from "../src/sculpt-repeat.js";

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
const leaf = { id: "leaf" };

await check("whole-number seeds keep the patterns they drew before words were allowed", () => {
	// layout stream, colour stream (seed + 1 before), detail 14, repeat jitter (seed + 7 before), the largest seed
	assert.deepEqual([partSeed(leaf, 0), partSeed(leaf, 0, 1), partSeed(leaf, 14), partSeed(leaf, 3, 7), partSeed(leaf, 999999)], [844673249, 3530840228, 1176436651, 1452560018, 1132586141]);
});

await check("a word seed draws one pinned pattern", () => {
	assert.deepEqual(["by the door", "leaves in the sea wind", "jars on the left shelf"].map((word) => partSeed(leaf, word)), [2801885126,  453973096,  3519516116]);
	assert.notEqual(partSeed(leaf, "by the door"), partSeed({ id: "stem" }, "by the door"), "the part id still separates two parts with one word");
	assert.equal(partSeed({ id: "leaf.mirror" }, "by the door"), partSeed(leaf, "by the door"), "a mirrored copy draws its source's pattern");
});

await check("the same word typed as composed or decomposed Hangul draws the same pattern", () => {
	const composed = "창가 화분", decomposed = composed.normalize("NFD");
	assert.notEqual(composed, decomposed);
	assert.equal(partSeed(leaf, decomposed), partSeed(leaf, composed));
	assert.equal(readSeed(decomposed, "seed"), composed);
});

await check("a recipe reads a word seed trimmed, and refuses an empty or overlong one", () => {
	assert.equal(readSeed("  by the door ", "seed"), "by the door");
	assert.equal(readSeed(undefined, "seed"), 0);
	assert.equal(readSeed(42, "seed"), 42);
	assert.throws(() => readSeed("   ", "seed"), /whole number from 0 to 999999 or a word/);
	assert.throws(() => readSeed("x".repeat(61), "seed"), /1 to 60 characters/);
	assert.throws(() => readSeed(1.5, "seed"), /whole number/);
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
