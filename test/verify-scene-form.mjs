// Box previs (src/scene-form.js): a project's form ("human" | "box") travels with the project like castStyle, a
// character may carry look "slab", a character added in a box project is a box person, and switching a character's
// look keeps its id and take. The agent's context is checked in verify-scene-form-context.mjs.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createProjectDocument, readProjectDocument, storeProjectSession, loadProjectSession } from "../src/project.js";
import { createCharacterEntry, createSceneDocument, NEW_CHARACTER_MODEL, PROXY_FIGURE_MODEL, readSceneDocument, serializeSceneDocument, takesCharacterLook } from "../src/scenes.js";
import { declarations as projectDeclarations } from "../src/commands/project.js";
import { SCENE_FORMS } from "../src/scene-form.js";
import { castFixture } from "./bus/cast-fixture.mjs";
import { projectFixture } from "./bus/project-fixture.mjs";

const ok = receipt => { assert.equal(receipt.ok, true, JSON.stringify(receipt)); return receipt; };
const memoryStorage = () => {
	const values = new Map();
	return { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, String(value)) };
};

test("a box project keeps its form through save and open; a file without form opens as human", () => {
	const scenesDocument = createSceneDocument({ seedCharacter: true });
	const written = createProjectDocument({ scenesDocument, name: "Boxes", form: "box" });
	assert.equal(written.form, "box");
	assert.equal(readProjectDocument(JSON.stringify(written)).project.form, "box", "form survives save and open");
	const legacy = { ...written };
	delete legacy.form;
	assert.equal(readProjectDocument(JSON.stringify(legacy)).project.form, "human", "a file from before the form opens as human");
	assert.equal(readProjectDocument(JSON.stringify({ ...written, form: "cube" })).project.form, "human", "an unknown form reads as human");
	assert.equal(createProjectDocument({ scenesDocument, name: "Default" }).form, "human");
});

test("the session record keeps the form", () => {
	const storage = memoryStorage();
	storeProjectSession("Boxes", { castStyle: "rig", form: "box" }, storage);
	assert.equal(loadProjectSession(storage).form, "box");
	storeProjectSession("Plain", {}, storage);
	assert.equal(loadProjectSession(storage).form, "human");
});

test("project.new and project.openStarter take an optional form", () => {
	const fresh = projectDeclarations.find(row => row.id === "project.new");
	const starter = projectDeclarations.find(row => row.id === "project.openStarter");
	assert.deepEqual(fresh.input.properties.form.enum, [...SCENE_FORMS]);
	assert.deepEqual(starter.input.properties.form.enum, [...SCENE_FORMS]);
	assert.equal(fresh.input.required.includes("form"), false);
});

test("a cast row keeps look slab only on the rig figure, and a named null look stays named", () => {
	const slab = createCharacterEntry({ id: "a", model: NEW_CHARACTER_MODEL, look: "slab" });
	assert.equal(slab.look, "slab");
	assert.equal(createCharacterEntry(slab).look, "slab", "the look survives normalizing again");
	assert.equal(Object.hasOwn(createCharacterEntry({ id: "a", model: NEW_CHARACTER_MODEL }), "look"), false, "a row with no look stays without the field");
	assert.equal(createCharacterEntry({ id: "a", model: NEW_CHARACTER_MODEL, look: null }).look, null, "a raised row names the launch look");
	assert.equal(createCharacterEntry({ id: "a", model: NEW_CHARACTER_MODEL, look: "cube" }).look, null, "an unknown look reads as the launch look");
	assert.equal(Object.hasOwn(createCharacterEntry({ id: "p", model: PROXY_FIGURE_MODEL, look: "slab" }), "look"), false, "the capsule figure takes no look");
	assert.equal(Object.hasOwn(createCharacterEntry({ id: "y", model: "y-bot-tpose", look: "slab" }), "look"), false, "an old Y Bot row takes no look");
	assert.equal(takesCharacterLook({ model: NEW_CHARACTER_MODEL }), true);
});

test("in a box project a new character is a box person; raising it keeps its id and take; undo lowers it again; save keeps it", async () => {
	const f = castFixture(projectFixture());
	try {
		ok(await f.run("project.new", { name: "Boxes", form: "box" }));
		assert.equal(f.project.metadata().form, "box", "project.new keeps the chosen form");
		ok(f.run("character.add", { character: { id: "box-a", x: 0, z: 0, layer: { waypoints: [{ id: "wp-1", frame: 12, x: 1, z: 2 }] } } }));
		ok(f.run("character.add", { character: { id: "cap-a", model: PROXY_FIGURE_MODEL, x: 2, z: 0 } }));
		const cast = () => f.cast.read();
		assert.equal(cast().find(row => row.id === "box-a").look, "slab", "a rig figure added in a box project is a box person");
		assert.equal(Object.hasOwn(cast().find(row => row.id === "cap-a"), "look"), false, "a capsule figure takes no look");
		// the starter figure and Add > Character go through spawnCharacter
		f.cast.spawnCharacter(NEW_CHARACTER_MODEL, 1, 1, { automatic: true });
		const spawned = cast().at(-1);
		assert.equal(spawned.look, "slab", "the starter figure of a box project is a box person");
		ok(f.run("character.remove", { characterId: spawned.id }));

		const take = { motionTake: cast().find(row => row.id === "box-a").motionTake, layer: cast().find(row => row.id === "box-a").layer };
		assert.equal(take.layer.waypoints.length, 1, "the box person has a root path");
		const raised = ok(f.run("character.update", { characterId: "box-a", patch: { look: null } }));
		const row = cast().find(entry => entry.id === "box-a");
		assert.equal(row.look, null, "raise: the launch look");
		assert.deepEqual({ motionTake: row.motionTake, layer: row.layer }, take, "raise keeps the take and the root path");
		assert.equal(cast().length, 2, "raise keeps the cast");
		ok(f.run("edit.undo", { receiptId: raised.receiptId }));
		assert.equal(cast().find(entry => entry.id === "box-a").look, "slab", "undo lowers it again");

		assert.equal(readProjectDocument(f.project.collectProjectSnapshot("Boxes")).project.form, "box", "the saved project keeps its form");
		// the scene document the project file carries: the cast rows as the cast holds them, read back as on open
		const scenes = createSceneDocument();
		scenes.scenes[0].stage = { ...scenes.scenes[0].stage, characters: cast() };
		const reread = readSceneDocument(serializeSceneDocument(readProjectDocument(JSON.stringify(createProjectDocument({ scenesDocument: scenes, name: "Boxes", form: "box" }))).project.scenesDocument));
		const looks = Object.fromEntries(reread.document.scenes[0].stage.characters.map(entry => [entry.id, entry.look]));
		assert.deepEqual(looks, { "box-a": "slab", "cap-a": undefined }, "save and open keep each character's look");
	} finally { f.dispose?.(); }
});

test("in a human project a new character draws the launch look; lowering makes it a box person", async () => {
	const f = castFixture(projectFixture());
	try {
		ok(await f.run("project.new", { name: "People" }));
		assert.equal(f.project.metadata().form, "human");
		ok(f.run("character.add", { character: { id: "man", x: 0, z: 0 } }));
		assert.notEqual(f.cast.read().find(row => row.id === "man").look, "slab");
		ok(f.run("character.update", { characterId: "man", patch: { look: "slab" } }));
		assert.equal(f.cast.read().find(row => row.id === "man").look, "slab", "lower: a human becomes a box person");
	} finally { f.dispose?.(); }
});
