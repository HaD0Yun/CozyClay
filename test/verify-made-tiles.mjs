#!/usr/bin/env node
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createSession } from "../src/scene-node/session.js";
import { useObjects } from "../src/scene-node/use-objects.js";
import { createSceneDocument } from "../src/scenes.js";
import { createSceneObject, normalizeSceneObject } from "../src/scene-objects.js";
import { madeCardMatches, madePayload, madeTileKey } from "../src/made-tile-payload.js";
import { dropAssetAt } from "../src/asset-drop.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

// A card the way the shelf gives it: a root with one child, from a scene.
const lamp = normalizeSceneObject({ ...createSceneObject("cylinder"), id: "lamp", name: "Desk lamp", x: 0, z: 0, note: "a reading light" });
const shade = normalizeSceneObject({ ...createSceneObject("cone"), id: "shade", name: "Shade", parent: "lamp", x: 0, y: 1.2, z: 0 });
const built = { name: lamp.name, note: lamp.note, records: [lamp, shade] };
const card = { ...built, id: `made-${"b".repeat(32)}`, thumb: null };
const frozen = JSON.stringify(card);

// 1. Payload and search.
const payload = madePayload(card);
expect("the payload carries the kind, id, name and records", payload.kind === "made" && payload.id === card.id && payload.label === "Desk lamp" && payload.records === card.records && payload.thumb === null);
expect("the tile key is the selection key", madeTileKey(card.id) === `made:${card.id}`);
expect("search finds a card by its name", madeCardMatches(card, "desk"));
expect("search finds a card by its note", madeCardMatches(card, "reading"));
expect("search leaves out a card that matches neither", !madeCardMatches(card, "crate"));
expect("no query shows every card", madeCardMatches(card, ""));

// Bind the editor's real object actions. The shelf does not own its own history.
const editor = createSession(createSceneDocument());
function Scene() {
	const view = useObjects(editor, { sceneObjects: editor.scene().objects, characters: [] });
	editor.bind(view, view.actions);
	return null;
}
renderToStaticMarkup(createElement(Scene));
const read = editor.view.objectDomain.read;
const before = read().map(row => row.id);
const selected = [], notes = [];
const spawn = { runStudioAction: (id, args) => { const receipt = editor.perform(id, args); return receipt.ok ? receipt : null; }, select: id => selected.push(id), objects: read, notify: line => notes.push(line) };
expect("a made payload is a known drop kind", dropAssetAt(payload, { x: 1, y: 0, z: 2 }, spawn) === true);
const after = read();
const added = after.filter(row => !before.includes(row.id));
const root = added.find(row => !row.parent), child = added.find(row => row.parent);
expect("the copy lands beside the scene's objects: root and child", added.length === 2 && after.length === before.length + 2, JSON.stringify(added.map(row => row.id)));
expect("the root stands at the drop point", root && Math.abs(root.x - 1) < 1e-9 && Math.abs(root.z - 2) < 1e-9, JSON.stringify(root));
expect("the child hangs off the copied root and keeps its offset", child && child.parent === root.id && Math.abs(child.x - 1) < 1e-6 && Math.abs(child.z - 2) < 1e-6 && Math.abs(child.y - 1.2) < 1e-6, JSON.stringify(child));
expect("the root is selected", selected.at(-1) === `object:${root?.id}`);
expect("the placed copy is ordinary scene content (no made stamp)", added.every(row => !row.made));
expect("the card does not change", JSON.stringify(card) === frozen);
dropAssetAt(payload, { x: -1, z: 0 }, spawn);
const twice = read().filter(row => !before.includes(row.id));
expect("a second place makes a second copy with other ids and names", twice.length === 4 && new Set(twice.map(row => row.id)).size === 4 && new Set(twice.map(row => row.name)).size === 4, JSON.stringify(twice.map(row => [row.id, row.name])));
editor.undoScene();
expect("one undo takes back one whole copy", read().filter(row => !before.includes(row.id)).length === 2);
editor.undoScene();
expect("a second undo leaves the scene as it was", JSON.stringify(read().map(row => row.id)) === JSON.stringify(before));

// 3. A card that cannot be placed.
const count = read().length;
dropAssetAt({ kind: "made", id: card.id, name: "Broken", records: [] }, { x: 0, z: 0 }, spawn);
expect("an empty card writes nothing and says why", read().length === count && notes.length === 1 && notes[0].includes("Broken"), JSON.stringify(notes));

if (failures) {
	console.log(`\nverify-made-tiles: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-tiles: all green");
process.exit(0);
