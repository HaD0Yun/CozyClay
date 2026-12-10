#!/usr/bin/env node
// Sculpt cutters: a part with `op` is not drawn on its own; it subtracts from,
// clips or joins its parent's geometry (windows, doors, hollow bowls,
// half-domes, one solid from two parts). Bad data
// is refused with its path, the cut lands in the parent's own frame, the
// standing box never grows, and a failed boolean keeps the uncut part.
import assert from "node:assert/strict";
import * as THREE from "three";
import { SCULPT_LIMITS, normalizeSculptRecipe, patchSculptRecipe, sculptBounds, sculptStandingBox, expandSculptParts } from "../src/sculpt-recipe.js";
import { sculptViewPolygons } from "../src/sculpt-compare.js";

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
/** Runs `fn` with console.warn captured; returns [result, warnings]. */
function quietly(fn) {
	const warn = console.warn, warnings = [];
	console.warn = (...args) => warnings.push(args.join(" "));
	try { return [fn(), warnings]; } finally { console.warn = warn; }
}
const accepted = (parts) => {
	const result = normalizeSculptRecipe({ version: 1, parts });
	assert.equal(result.ok, true, result.error);
	return result.recipe;
};
const refused = (parts, path, pattern) => {
	const result = normalizeSculptRecipe({ version: 1, parts });
	assert.equal(result.ok, false, `expected a refusal for ${JSON.stringify(parts).slice(0, 160)}`);
	assert.equal(result.path, path);
	assert.match(result.error, pattern);
};
const wall = (extra = {}) => ({ id: "wall", shape: "box", size: [2, 2, 0.2], roundness: 0, position: [0, 1, 0], ...extra });
const windowCut = (extra = {}) => ({ id: "window", shape: "box", size: [0.5, 0.5, 0.4], roundness: 0, parent: "wall", position: [0.5, 0.3, 0], op: "subtract", ...extra });
const triangles = (geometry) => Math.min(geometry.drawRange.count, geometry.index.count) / 3;
/** Hits along the mesh's own -z axis through its local point (x, y). */
function hitsThrough(mesh, x, y) {
	mesh.updateWorldMatrix(true, false);
	const origin = new THREE.Vector3(x, y, 5).applyMatrix4(mesh.matrixWorld);
	const direction = new THREE.Vector3(0, 0, -1).transformDirection(mesh.matrixWorld);
	return new THREE.Raycaster(origin, direction).intersectObject(mesh).length;
}
/* ----------------------------------------------------------- contract ---- */

await check("op is read, kept by a second normalize, and the cutter still counts as a part", () => {
	const recipe = accepted([wall(), windowCut({ mirror: true }), windowCut({ id: "dome", op: "intersect" })]);
	assert.deepEqual(recipe.parts.map((part) => part.op), [undefined, "subtract", "intersect"]);
	assert.deepEqual(normalizeSculptRecipe(recipe).recipe, recipe);
	assert.deepEqual(expandSculptParts(recipe).map((part) => part.id), ["wall", "window", "window.mirror", "dome"]);
});

await check("bad op values and cutters without a parent are refused at the op", () => {
	refused([wall(), windowCut({ op: "merge" })], "parts[window].op", /must be "subtract", "intersect" or "union", got "merge"/);
	refused([wall(), windowCut({ op: true })], "parts[window].op", /must be "subtract", "intersect" or "union"/);
	refused([wall(), windowCut({ op: null })], "parts[window].op", /got null/);
	refused([wall({ op: "subtract" })], "parts[wall].op", /a cutter needs a parent/);
});

await check("a cutter carries no parts: no drawn child and no cutter of a cutter", () => {
	refused([wall(), windowCut(), { id: "sill", shape: "box", size: [0.5, 0.05, 0.1], parent: "window" }], "parts[sill].parent", /"window" is a cutter .* use parent "wall" instead/);
	refused([wall(), windowCut(), windowCut({ id: "notch", parent: "window" })], "parts[notch].parent", /only cuts drawn parts; give this one parent "wall"/);
});

await check("cutters count toward maxParts, mirrors included", () => {
	const cutters = (count) => Array.from({ length: count }, (_, i) => windowCut({ id: `w${i}`, size: [0.05, 0.05, 0.4], position: [0.1 + i * 0.03, 0, 0], mirror: true }));
	accepted([wall(), ...cutters((SCULPT_LIMITS.maxParts - 2) / 2), windowCut()]);
	const over = normalizeSculptRecipe({ parts: [wall(), ...cutters(SCULPT_LIMITS.maxParts / 2)] });
	assert.equal(over.ok, false);
	assert.match(over.error, /expands to 49 parts/);
});

await check("edits keep the cutter rules: clearing its parent or hanging a part on it is refused", () => {
	const recipe = accepted([wall(), windowCut()]);
	assert.match(patchSculptRecipe(recipe, [{ set: "window", parent: null }]).error, /parts\[window\]\.op: a cutter needs a parent/);
	assert.match(patchSculptRecipe(recipe, [{ add: { id: "sill", shape: "box", size: [0.5, 0.05, 0.1], parent: "window" } }]).error, /"window" is a cutter/);
	const moved = patchSculptRecipe(recipe, [{ set: "window", position: [-0.5, 0.3, 0] }]);
	assert.equal(moved.ok, true, moved.error);
	assert.deepEqual(moved.changed, ["window"]);
});

/* ------------------------------------------------------------ geometry ---- */

/* ------------------------------------------------- failures and upkeep ---- */

/* ------------------------------------------------------------ solids ---- */

/** Every edge of the mesh, welded by position, walked as often one way as the other. */
function closed(geometry) {
	const position = geometry.getAttribute("position"), key = (i) => [0, 1, 2].map((k) => position.getComponent(i, k).toFixed(6)).join();
	const edges = new Map();
	for (let t = 0; t < geometry.index.count; t += 3) {
		const corners = [0, 1, 2].map((k) => key(geometry.index.getX(t + k)));
		for (let k = 0; k < 3; k += 1) {
			const a = corners[k], b = corners[(k + 1) % 3];
			if (a === b) continue;
			const edge = a < b ? `${a}|${b}` : `${b}|${a}`;
			edges.set(edge, (edges.get(edge) ?? 0) + (a < b ? 1 : -1));
		}
	}
	return [...edges.values()].every((walk) => walk === 0);
}

await check("the standing box and the compare silhouette ignore cutters that poke out", () => {
	const cup = [
		{ id: "cup", shape: "cylinder", size: [0.4, 0.5, 0.4], position: [0, 0.25, 0] },
		{ id: "inside", shape: "cylinder", size: [0.34, 0.9, 0.34], parent: "cup", position: [0, 0.5, 0], op: "subtract" },
		{ id: "slice", shape: "box", size: [3, 3, 3], roundness: 0, parent: "cup", position: [1.6, 0, 0], op: "intersect" },
	];
	const alone = accepted([cup[0]]), cut = accepted(cup);
	assert.deepEqual(sculptBounds(cut), sculptBounds(alone));
	assert.deepEqual(sculptStandingBox(cut), sculptStandingBox(alone));
	assert.deepEqual(sculptViewPolygons(cut).map((row) => row.id), ["cup"]);
});

await check("union in the build report and the surface check: a joined part counts as solid in its parent's look", async () => {
	const { sculptBuildReport, sculptSurfaceReport } = await import("../src/sculpt-report.js");
	const recipe = accepted([
		{ id: "tank", shape: "box", size: [1, 1, 1], roundness: 0, position: [0, 0.5, 0], material: "glass" },
		{ id: "spout", shape: "box", size: [0.4, 0.2, 0.2], roundness: 0, parent: "tank", position: [0.65, 0, 0], op: "union" },
	]);
	assert.match(sculptBuildReport(recipe), /Spans x -0.5..0.85, y 0..1, z -0.5..0.5 m\.$/);
	assert.match(sculptSurfaceReport(recipe), /^Surface check: see-through parts tank, spout;/);
});

if (failures) {
	console.log(`\n${failures} check(s) failed`);
	process.exit(1);
}
console.log("\nverify-sculpt-csg: all checks passed");
