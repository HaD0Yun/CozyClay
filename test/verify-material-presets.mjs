#!/usr/bin/env node
// Material presets: a sculpt part's and a primitive's surface look is a name in
// the record (material, finish), refused when unknown.
import assert from "node:assert/strict";
import { normalizeSculptRecipe, patchSculptRecipe, expandSculptParts } from "../src/kernel/sculpt-kernel.js";
import { FINISH_ROUGHNESS, MATERIAL_FINISHES, MATERIAL_LOOKS, MATERIAL_PRESETS, lookTint } from "../src/kernel/doc-store.js";
import { normalizeSceneObject, updateSceneObject, objectPatchFields, serializeScene, loadScene } from "../src/kernel/doc-store.js";
import { elementByPath } from "../src/studio-elements.js";
import { elementReadback, elementSetSchema } from "../src/commands/elements.js";
import { validateStudioSchema } from "../src/studio-agent-protocol.js";
import "../src/commands/elements/object.js";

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
const part = (id, extra = {}) => ({ id, shape: "box", size: [1, 0.2, 0.5], ...extra });
const recipeOf = (...parts) => {
	const result = normalizeSculptRecipe({ parts });
	assert.equal(result.ok, true, result.error);
	return result.recipe;
};
const cube = (extra = {}) => normalizeSceneObject({ id: "box-1", renderer: "cube", x: 0, z: 0, ...extra });

/* ------------------------------------------------------------ recipe ---- */

await check("a part takes a preset and a finish; a recipe without them is unchanged", () => {
	const plain = recipeOf(part("a"));
	assert.equal("material" in plain.parts[0], false);
	assert.equal("finish" in plain.parts[0], false);
	const looked = recipeOf(part("cart", { color: "#c24a3b", material: "wood", finish: "gloss" }));
	assert.deepEqual([looked.parts[0].material, looked.parts[0].finish, looked.parts[0].color], ["wood", "gloss", "#c24a3b"]);
	assert.deepEqual(recipeOf(...looked.parts), looked, "normalizing again changes nothing");
	for (const name of MATERIAL_PRESETS) assert.equal(recipeOf(part("p", { material: name })).parts[0].material, name);
});

await check("an unknown preset or finish is refused with its path and the allowed names", () => {
	const bad = normalizeSculptRecipe({ parts: [part("roof", { material: "thatch" })] });
	assert.equal(bad.ok, false);
	assert.equal(bad.path, "parts[roof].material");
	assert.match(bad.error, /must be one of clay, wood, straw, .*foliage; got "thatch"/);
	const finish = normalizeSculptRecipe({ parts: [part("roof", { finish: "shiny" })] });
	assert.equal(finish.path, "parts[roof].finish");
	assert.match(finish.error, /matte, satin, gloss/);
	assert.equal(normalizeSculptRecipe({ parts: [part("roof", { material: 3 })] }).ok, false);
});

await check("an edit sets or clears a preset, and a mirror keeps it", () => {
	const base = recipeOf(part("arm", { position: [0.6, 0, 0], mirror: true }));
	const set = patchSculptRecipe(base, [{ set: "arm", material: "metal", finish: "satin" }]);
	assert.equal(set.ok, true, set.error);
	assert.deepEqual(expandSculptParts(set.recipe).map((p) => [p.id, p.material, p.finish]), [["arm", "metal", "satin"], ["arm.mirror", "metal", "satin"]]);
	const cleared = patchSculptRecipe(set.recipe, [{ set: "arm", material: null, finish: null }]);
	assert.equal(cleared.ok, true, cleared.error);
	assert.deepEqual(cleared.recipe, base);
	assert.equal(patchSculptRecipe(base, [{ set: "arm", material: "chrome" }]).path, "parts[arm].material");
});

/* ------------------------------------------------------------ record ---- */

await check("a primitive keeps material and finish through normalize and a save round trip", () => {
	const object = cube({ material: "brick", finish: "matte" });
	assert.deepEqual([object.material, object.finish], ["brick", "matte"]);
	const loaded = loadScene(serializeScene([object]));
	assert.equal(loaded.status, "valid");
	assert.deepEqual(loaded.objects[0], object);
	const plain = cube();
	assert.equal("material" in plain || "finish" in plain, false, "a record without a preset stays as it was");
	const junk = cube({ material: "marble", finish: "wet" });
	assert.equal("material" in junk || "finish" in junk, false, "unknown names are dropped on load");
	const light = normalizeSceneObject({ id: "l", renderer: "light", material: "metal" });
	assert.equal("material" in light, false, "only primitives draw a preset");
});

await check("object.update sets, clears and ignores; its field list names the keys on primitives only", () => {
	const [made] = updateSceneObject([cube()], "box-1", { material: "glass", finish: "matte" });
	assert.deepEqual([made.material, made.finish], ["glass", "matte"]);
	const same = [made];
	assert.equal(updateSceneObject(same, "box-1", { material: "glass" }), same, "no change, same array");
	assert.equal(updateSceneObject(same, "box-1", { material: "marble" }), same, "unknown name ignored");
	const [cleared] = updateSceneObject(same, "box-1", { material: null });
	assert.equal(normalizeSceneObject(cleared).material, undefined);
	assert.ok(objectPatchFields(made).includes("material") && objectPatchFields(made).includes("finish"));
	assert.equal(objectPatchFields({ renderer: "light" }).includes("material"), false);
});

await check("object.set refuses an unknown preset with its path, reads a set one back; the declaration mirrors the table", () => {
	assert.throws(() => validateStudioSchema(elementSetSchema("object"), { id: "box-1", set: { material: "marble" } }), /\$\.set\.material: "marble" is not one of: clay, wood/);
	validateStudioSchema(elementSetSchema("object"), { id: "box-1", set: { material: "straw", finish: "satin" } });
	assert.deepEqual(elementReadback("object", cube({ material: "wood" })).filter((row) => /material|finish/.test(row.path)), [{ path: "object.material", text: "wood" }]);
	assert.equal(elementReadback("object", cube()).some((row) => /material|finish/.test(row.path)), false, "a plain object's receipt stays as short as before");
	assert.deepEqual(elementByPath("object.material").enum, [...MATERIAL_PRESETS]);
	assert.deepEqual(elementByPath("object.finish").enum, [...MATERIAL_FINISHES]);
});

if (failures) {
	console.log(`verify-material-presets: ${failures} failed`);
	process.exit(1);
}
console.log("verify-material-presets: all checks passed");
