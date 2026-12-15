#!/usr/bin/env node
// The sculpt object (#730): a scene record that carries a recipe instead of an
// asset. Its box is measured from the recipe, it round-trips through the scene
// document and duplicates with its recipe.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
	SCULPT_KIND,
	createSceneObject,
	createSculptObject,
	loadScene,
	normalizeSceneObject,
	objectPatchFields,
	serializeScene,
	updateSceneObject,
} from "../src/scene-objects.js";
import { sculptStandingBox } from "../src/sculpt-recipe.js";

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
const turtle = JSON.parse(readFileSync(new URL("./fixtures/sculpt-nerd-turtle.json", import.meta.url), "utf8"));
const pillar = { parts: [{ id: "body", shape: "cylinder", size: [0.4, 1.2, 0.4], position: [0, 0.6, 0] }] };

/* -------------------------------------------------------- the record ---- */

await check("a sculpt is minted from a recipe, never from the catalogue", () => {
	assert.equal(createSceneObject(SCULPT_KIND), null);
	const { object, error } = createSculptObject({ recipe: turtle, name: "Nerd turtle" }, [], { x: 1, z: -2, rot: 30 });
	assert.equal(error, undefined);
	assert.equal(object.renderer, SCULPT_KIND);
	assert.equal(object.name, "Nerd turtle");
	assert.deepEqual([object.x, object.z, object.rot], [1, -2, 30]);
	const box = sculptStandingBox(object.recipe);
	assert.deepEqual(object.footprint, box.footprint);
	assert.equal(object.height, box.height);
	assert.ok(object.height > 0.8 && object.height < 1, `the turtle stands ${object.height} m`);
});

await check("a recipe that cannot be drawn comes back as the reason, not a null", () => {
	const { object, error } = createSculptObject({ recipe: { parts: [{ id: "x", shape: "teapot", size: [1, 1, 1] }] } });
	assert.equal(object, undefined);
	assert.match(error, /parts\[x\]\.shape/);
});

await check("ids and names are unique against the scene", () => {
	const first = createSculptObject({ recipe: pillar }).object;
	const second = createSculptObject({ recipe: pillar }, [first]).object;
	assert.deepEqual([first.id, first.name, second.id, second.name], ["sculpt", "Sculpt", "sculpt-2", "Sculpt 2"]);
});

await check("the scene document round-trips a sculpt, and the box is re-measured, not trusted", () => {
	const { object } = createSculptObject({ recipe: turtle });
	const tampered = { ...object, footprint: { width: 9, depth: 9 }, height: 9 };
	const loaded = loadScene(serializeScene([tampered]));
	assert.equal(loaded.dropped, 0);
	assert.deepEqual(loaded.objects[0].recipe, object.recipe);
	assert.deepEqual(loaded.objects[0].footprint, object.footprint);
	assert.equal(loaded.objects[0].height, object.height);
});

await check("a stored sculpt whose recipe cannot be drawn is dropped, like a cutout without its picture", () => {
	const { object } = createSculptObject({ recipe: pillar });
	assert.equal(normalizeSceneObject({ ...object, recipe: undefined }), null);
	assert.equal(normalizeSceneObject({ ...object, recipe: { parts: [{ id: "a", shape: "blob", size: [0, 1, 1] }] } }), null);
	assert.equal(loadScene(serializeScene([{ ...object, recipe: null }])).dropped, 1);
});

await check("recipe is a patch field; a bad recipe patch leaves the sculpt untouched", () => {
	const { object } = createSculptObject({ recipe: pillar });
	assert.ok(objectPatchFields(object).includes("recipe"));
	assert.equal(objectPatchFields(createSceneObject("cube")).includes("recipe"), false);
	const rows = [object];
	assert.equal(updateSceneObject(rows, object.id, { recipe: { parts: [] } }), rows, "nothing changed");
	const taller = { parts: [{ ...pillar.parts[0], size: [0.4, 2, 0.4], position: [0, 1, 0] }] };
	const [patched] = updateSceneObject(rows, object.id, { recipe: taller });
	assert.equal(patched.height, 2);
	assert.equal(patched.recipe.parts[0].size[1], 2);
});

/* --------------------------------------------- the command bus (real) ---- */

if (failures) {
	console.log(`\n${failures} check(s) failed`);
	process.exit(1);
}
console.log("\nverify-sculpt-object: all checks passed");
