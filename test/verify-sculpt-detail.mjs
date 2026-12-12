#!/usr/bin/env node
// Sculpt surface detail, gradients and scatter: three additive recipe features
// that keep a prop from reading as smooth single-colour plastic. Bad data is
// refused with its path; the same recipe always draws the same geometry; and
// nothing pokes out of the size box the record measures.
import assert from "node:assert/strict";
import { SCULPT_LIMITS, expandSculptParts, normalizeSculptRecipe, patchSculptRecipe } from "../src/kernel/sculpt-kernel.js";
import { sculptViewPolygons } from "../src/kernel/sculpt-kernel.js";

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
const accepted = (input) => {
	const result = normalizeSculptRecipe(input);
	assert.equal(result.ok, true, result.error);
	return result.recipe;
};
const refused = (input, path, pattern) => {
	const result = normalizeSculptRecipe(input);
	assert.equal(result.ok, false, `expected a refusal for ${JSON.stringify(input).slice(0, 160)}`);
	assert.equal(result.path, path, result.error);
	if (pattern) assert.match(result.error, pattern);
};
const blob = (id, extra = {}) => ({ id, shape: "blob", size: [0.8, 0.6, 0.5], ...extra });
const scatter = (id, extra = {}) => ({ id, shape: "scatter", item: "blade", count: 200, size: [1, 0.3, 1], ...extra });
const one = (part) => accepted({ parts: [part] }).parts[0];

/* ------------------------------------------------------------- detail ---- */

await check("detail is read with defaults, and a second normalize changes nothing", () => {
	const recipe = accepted({ parts: [blob("cloud", { detail: { amount: 0.6 } }), blob("rock", { detail: { amount: 1, scale: 7, seed: 42 } })] });
	assert.deepEqual(recipe.parts[0].detail, { amount: 0.6, scale: 4, seed: 0 });
	assert.deepEqual(recipe.parts[1].detail, { amount: 1, scale: 7, seed: 42 });
	assert.deepEqual(accepted(recipe), recipe);
	assert.equal(one(blob("smooth")).detail, undefined, "no detail unless asked");
});

await check("bad detail is refused with the field's path, never clamped", () => {
	refused({ parts: [blob("a", { detail: 0.5 })] }, "parts[a].detail", /must be an object/);
	refused({ parts: [blob("a", { detail: { scale: 3 } })] }, "parts[a].detail.amount", /required/);
	refused({ parts: [blob("a", { detail: { amount: 1.5 } })] }, "parts[a].detail.amount", /0 to 1/);
	// a scale outside 1..12 is the one slip read as meant (clamped): a refusal costs the model the recipe again (verify-sculpt-forgive.mjs)
	refused({ parts: [blob("a", { detail: { amount: 0.5, scale: "big" } })] }, "parts[a].detail.scale");
	refused({ parts: [blob("a", { detail: { amount: 0.5, seed: 1.5 } })] }, "parts[a].detail.seed", /whole number/);
	refused({ parts: [blob("a", { detail: { amount: 0.5, bumps: 3 } })] }, "parts[a].detail.bumps", /unknown key/);
	refused({ parts: [scatter("g", { detail: { amount: 0.5 } })] }, "parts[g].detail", /scatter/);
});

/* ----------------------------------------------------------- gradient ---- */

await check("gradient is read with defaults and refused when bad", () => {
	assert.deepEqual(one(blob("a", { gradient: { color: "#fff" } })).gradient, { color: "#ffffff", axis: "y", from: 0, to: 1 });
	assert.deepEqual(one(blob("a", { gradient: { color: "#FF8800", axis: "x", from: 0.2, to: 0.9 } })).gradient, { color: "#ff8800", axis: "x", from: 0.2, to: 0.9 });
	refused({ parts: [blob("a", { gradient: "#ffffff" })] }, "parts[a].gradient");
	refused({ parts: [blob("a", { gradient: { axis: "y" } })] }, "parts[a].gradient.color", /required/);
	refused({ parts: [blob("a", { gradient: { color: "blue" } })] }, "parts[a].gradient.color", /#rgb/);
	refused({ parts: [blob("a", { gradient: { color: "#fff", axis: "w" } })] }, "parts[a].gradient.axis", /y, x, z/);
	refused({ parts: [blob("a", { gradient: { color: "#fff", to: 2 } })] }, "parts[a].gradient.to");
});

/* ------------------------------------------------------------ scatter ---- */

await check("scatter is read with defaults; its keys belong to it alone", () => {
	assert.deepEqual(one(scatter("g")), { id: "g", shape: "scatter", size: [1, 0.3, 1], position: [0, 0, 0], rotation: [0, 0, 0], color: "#c2c6c8", item: "blade", count: 200, seed: 0, spread: "ground" });
	refused({ parts: [scatter("g", { item: "rock" })] }, "parts[g].item", /blade, tuft/);
	refused({ parts: [scatter("g", { item: undefined })] }, "parts[g].item");
	refused({ parts: [scatter("g", { count: 0 })] }, "parts[g].count", /1 to 4000/);
	refused({ parts: [scatter("g", { count: 4001 })] }, "parts[g].count");
	refused({ parts: [scatter("g", { count: 2.5 })] }, "parts[g].count");
	refused({ parts: [scatter("g", { spread: "sky" })] }, "parts[g].spread");
	refused({ parts: [scatter("g", { roundness: 0.5 })] }, "parts[g].roundness", /does not apply to a scatter/);
	refused({ parts: [blob("a", { count: 10 })] }, "parts[a].count", /does not apply to a blob/);
});

await check("a scatter counts as one part, and the recipe's items are capped", () => {
	const recipe = accepted({ parts: [scatter("a", { count: 4000 }), scatter("b", { count: 4000 }), scatter("c", { count: 4000 })] });
	assert.equal(expandSculptParts(recipe).length, 3);
	refused({ parts: [scatter("a", { count: 4000 }), scatter("b", { count: 4000 }), scatter("c", { count: 4000 }), scatter("d", { count: 1 })] }, "recipe.parts", /12001 items.*12000/);
	refused({ parts: [scatter("a", { count: 3000, position: [1, 0, 0], mirror: true }), scatter("b", { count: 4000 }), scatter("c", { count: 2001 })] }, "recipe.parts", /12001 items with mirrors/);
	assert.equal(SCULPT_LIMITS.maxScatterItems, 12000);
});

await check("the compare hulls a ground scatter's box and a shell scatter's ellipsoid", () => {
	const recipe = accepted({ parts: [scatter("g", { size: [2, 0.2, 1] }), scatter("crown", { item: "leaf", spread: "shell", size: [1, 1, 1], position: [0, 1, 0] })] });
	const polygons = sculptViewPolygons(recipe);
	const width = (id) => {
		const xs = polygons.filter((entry) => entry.id === id).flatMap((entry) => entry.polygon.map(([x]) => x));
		return Math.max(...xs) - Math.min(...xs);
	};
	assert.ok(Math.abs(width("g") - 2) < 1e-6, `ground width ${width("g")}`);
	assert.ok(Math.abs(width("crown") - 1) < 0.01, `shell width ${width("crown")}`);
});

/* -------------------------------------------------------------- edits ---- */

await check("edits set and clear the new fields; a new shape drops scatter's keys", () => {
	const recipe = accepted({ parts: [blob("a"), scatter("g")] });
	const set = patchSculptRecipe(recipe, [{ set: "a", detail: { amount: 0.4 }, gradient: { color: "#ffeecc" } }]);
	assert.equal(set.ok, true, set.error);
	assert.equal(set.recipe.parts[0].detail.amount, 0.4);
	const cleared = patchSculptRecipe(set.recipe, [{ set: "a", detail: null, gradient: null }]);
	assert.equal(cleared.ok, true, cleared.error);
	assert.equal(cleared.recipe.parts[0].detail, undefined);
	assert.equal(cleared.recipe.parts[0].gradient, undefined);
	const reshaped = patchSculptRecipe(recipe, [{ set: "g", shape: "blob" }]);
	assert.equal(reshaped.ok, true, reshaped.error);
	for (const key of ["item", "count", "seed", "spread"]) assert.equal(reshaped.recipe.parts[1][key], undefined, key);
});

if (failures) {
	console.log(`\n${failures} check(s) failed`);
	process.exit(1);
}
console.log("\nverify-sculpt-detail: all checks passed");
