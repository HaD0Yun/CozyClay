#!/usr/bin/env node
// #1212: a character without a description has none, and its name comes from
// its model (plus a suffix from its id), never from an invented description.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createCharacterEntry, createSceneStage, readSceneDocument } from "../src/scenes.js";

const PLACEHOLDERS = ["a young woman in a tan coat", "a man in a dark coat", "a person"];

test("a character created without a subject carries no placeholder text", () => {
	const made = [createCharacterEntry({ id: "char-1" }, 0), createCharacterEntry({ id: "char-2", model: "x-bot-tpose" }, 1), createCharacterEntry(null, 2)];
	const legacy = createSceneStage({ showB: true, charA: {}, charB: {} }).characters;
	for (const entry of [...made, ...legacy]) {
		assert.ok(!PLACEHOLDERS.includes(entry.subject), `${entry.id} got an invented subject: ${JSON.stringify(entry.subject)}`);
		assert.equal(entry.subject, "", `${entry.id} has no subject`);
	}
	assert.equal(createCharacterEntry({ id: "char-1", subject: "Alex in a red scarf" }).subject, "Alex in a red scarf", "a typed subject is kept");
});

test("a stored scene whose character subject is a placeholder loads with no subject", () => {
	const stage = createSceneStage({ characters: PLACEHOLDERS.map((subject, i) => ({ id: `char-${i + 1}`, subject })) });
	assert.deepEqual(stage.characters.map((entry) => entry.subject), ["", "", ""]);
	const raw = JSON.stringify({ version: 5, activeSceneId: "s1", scenes: [{ id: "s1", name: "SCENE 01", objects: [], stage: { characters: [
		{ id: "char-a", model: "y-bot-tpose", subject: "a young woman in a tan coat" },
		{ id: "char-b", model: "x-bot-tpose", subject: "a man in a dark coat" },
		{ id: "char-3", model: "proxy-figure", subject: "a person" },
		{ id: "char-4", model: "y-bot-tpose", subject: "Mina, the courier" },
	] } }] });
	const loaded = readSceneDocument(raw).document.scenes[0].stage.characters;
	assert.deepEqual(loaded.map((entry) => entry.subject), ["", "", "", "Mina, the courier"]);
});

test("the name helper is a leaf module, so Node-side callers such as the MCP handlers can import it", async () => {
	const { readFileSync } = await import("node:fs");
	const source = readFileSync(new URL("../src/character-name.js", import.meta.url), "utf8");
	const imports = [...source.matchAll(/^import [^;]* from "([^"]+)";/gm)].map((match) => match[1]);
	assert.deepEqual(imports, ["./locale.js", "./lowvis/studio/figure.js"], `src/character-name.js imports ${JSON.stringify(imports)}; stage-startup-defaults.js would pull in three`);
	const figure = readFileSync(new URL("../src/lowvis/studio/figure.js", import.meta.url), "utf8");
	assert.equal([...figure.matchAll(/^import /gm)].length, 0, "figure.js (the look the label names) imports nothing");
});
