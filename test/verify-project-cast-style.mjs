// Cast style (rig / capsule / hybrid) is chosen when a project is created and
// travels with it: the file, the session record, the project.new command, the
// agent context and the analytics mirror. A new project starts on an empty
// stage, so the cast guards accept zero characters.
import "./english.mjs";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	CAST_STYLES, DEFAULT_CAST_STYLE, normalizeCastStyle, createProjectDocument, readProjectDocument,
	animationCopyOfStoryboard, storeProjectSession, loadProjectSession,
} from "../src/project.js";
import { createSceneDocument, PROXY_FIGURE_MODEL } from "../src/scenes.js";
import { addCharacterEntries } from "../src/shell/add-character-entries.js";

const memoryStorage = () => {
	const values = new Map();
	return { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, String(value)) };
};

test("normalizeCastStyle keeps the three styles and reads anything else as hybrid", () => {
	assert.deepEqual([...CAST_STYLES], ["rig", "capsule", "hybrid"]);
	assert.equal(DEFAULT_CAST_STYLE, "hybrid");
	for (const style of CAST_STYLES) assert.equal(normalizeCastStyle(style), style);
	for (const value of [undefined, null, "", "Rig", "proxy", 3, {}]) assert.equal(normalizeCastStyle(value), "hybrid");
});

test("the project file writes castStyle and an old file without it opens as hybrid", () => {
	const scenesDocument = createSceneDocument();
	const written = createProjectDocument({ scenesDocument, name: "Capsules", castStyle: "capsule" });
	assert.equal(written.castStyle, "capsule");
	assert.equal(readProjectDocument(JSON.stringify(written)).project.castStyle, "capsule", "castStyle survives save and open");
	const legacy = { ...written };
	delete legacy.castStyle;
	assert.equal(readProjectDocument(JSON.stringify(legacy)).project.castStyle, "hybrid", "a file from before the choice opens as hybrid");
	assert.equal(readProjectDocument(JSON.stringify({ ...written, castStyle: "giant" })).project.castStyle, "hybrid", "an unknown style reads as hybrid");
	assert.equal(createProjectDocument({ scenesDocument, name: "Default" }).castStyle, "hybrid");
	const storyboard = readProjectDocument(JSON.stringify({ ...createProjectDocument({ scenesDocument, name: "Boards", castStyle: "rig" }), previsMode: "storyboard" })).project;
	assert.equal(animationCopyOfStoryboard(storyboard).castStyle, "rig", "the animation copy of a storyboard file keeps the cast style");
});

test("the session record keeps castStyle", () => {
	const storage = memoryStorage();
	assert.equal(storeProjectSession("Boards", { castStyle: "capsule" }, storage), true);
	assert.deepEqual(({ ...loadProjectSession(storage), updatedAt: 0 }), { name: "Boards", castStyle: "capsule", updatedAt: 0 });
	assert.equal(storeProjectSession("Clips", undefined, storage), true);
	assert.equal(loadProjectSession(storage).castStyle, "hybrid", "a call without a style stores the default style");
});

test("Add > Character always offers the rig figure (in the default cube look) and Capsule figure; the cast style picks the first", () => {
	const order = style => addCharacterEntries(style).map(entry => entry.model);
	assert.deepEqual(order("rig"), ["x-bot-tpose", PROXY_FIGURE_MODEL]);
	assert.deepEqual(order("hybrid"), ["x-bot-tpose", PROXY_FIGURE_MODEL]);
	assert.deepEqual(order("capsule"), [PROXY_FIGURE_MODEL, "x-bot-tpose"]);
	assert.deepEqual(addCharacterEntries("rig").map(entry => entry.add), ["character", "capsule"], "the rig figure entry keeps data-add=character");
	assert.equal(addCharacterEntries("rig")[0].label(), "Cube figure", "a launch that names no look draws the cube figure");
});
