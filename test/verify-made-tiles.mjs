#!/usr/bin/env node
// A made card in the Content pane's Props folder: the tile's payload and the pane's search over name and note
// (src/made-tile-payload.js); the drop of a card (src/asset-drop.js, kind "made") through the real bus: a fresh copy
// beside the scene's objects as ONE undo step, the root selected, the card unchanged; a card that cannot be placed
// tells why and writes nothing; and the one notice line a save gives (src/made-autosave.js madeSavedLine).
import { createSceneObject, normalizeSceneObject } from "../src/kernel/doc-store.js";
import { madeCardFromRoot } from "../src/made-card-collect.js";
import { madeCardMatches, madePayload, madeTileKey } from "../src/made-tile-payload.js";
import { dropAssetAt } from "../src/asset-drop.js";
import { madeSavedLine } from "../src/made-autosave.js";
import { objectsFixture } from "./bus/objects-fixture.mjs";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

// A card the way the shelf gives it: a root with one child, from a scene.
const lamp = normalizeSceneObject({ ...createSceneObject("cylinder"), id: "lamp", name: "Desk lamp", x: 3, z: -2, note: "a reading light" });
const shade = normalizeSceneObject({ ...createSceneObject("cone"), id: "shade", name: "Shade", parent: "lamp", x: 3, y: 1.2, z: -2 });
const built = madeCardFromRoot([lamp, shade], "lamp", { sceneId: "scene-a", madeAt: 1 });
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

// 2. Drop through the real bus.
const f = objectsFixture();
const before = f.objects.read().map(row => row.id);
const selected = [], notes = [];
const spawn = { runStudioAction: (id, args) => { const receipt = f.run(id, args); return receipt.ok ? receipt : null; }, select: id => selected.push(id), objects: () => f.objects.read(), notify: line => notes.push(line) };
expect("a made payload is a known drop kind", dropAssetAt(payload, { x: 1, y: 0, z: 2 }, spawn) === true);
const after = f.objects.read();
const added = after.filter(row => !before.includes(row.id));
const root = added.find(row => !row.parent), child = added.find(row => row.parent);
expect("the copy lands beside the scene's objects: root and child", added.length === 2 && after.length === before.length + 2, JSON.stringify(added.map(row => row.id)));
expect("the root stands at the drop point", root && Math.abs(root.x - 1) < 1e-9 && Math.abs(root.z - 2) < 1e-9, JSON.stringify(root));
expect("the child hangs off the copied root and keeps its offset", child && child.parent === root.id && Math.abs(child.x - 1) < 1e-6 && Math.abs(child.z - 2) < 1e-6 && Math.abs(child.y - 1.2) < 1e-6, JSON.stringify(child));
expect("the root is selected", selected.at(-1) === `object:${root?.id}`);
expect("the placed copy is ordinary scene content (no made stamp)", added.every(row => !row.made));
expect("the card does not change", JSON.stringify(card) === frozen);
dropAssetAt(payload, { x: -1, z: 0 }, spawn);
const twice = f.objects.read().filter(row => !before.includes(row.id));
expect("a second place makes a second copy with other ids and names", twice.length === 4 && new Set(twice.map(row => row.id)).size === 4 && new Set(twice.map(row => row.name)).size === 4, JSON.stringify(twice.map(row => [row.id, row.name])));
f.run("edit.undo", {});
expect("one undo takes back one whole copy", f.objects.read().filter(row => !before.includes(row.id)).length === 2);
f.run("edit.undo", {});
expect("a second undo leaves the scene as it was", JSON.stringify(f.objects.read().map(row => row.id)) === JSON.stringify(before));

// 3. A card that cannot be placed.
const count = f.objects.read().length;
dropAssetAt({ kind: "made", id: card.id, name: "Broken", records: [] }, { x: 0, z: 0 }, spawn);
expect("an empty card writes nothing and says why", f.objects.read().length === count && notes.length === 1 && notes[0].includes("Broken"), JSON.stringify(notes));
f.dispose();

// 4. The save notice.
const line = madeSavedLine([card.id], [card]);
expect("the save notice names the saved card and the folder", line.includes("Desk lamp") && line.includes("Props"), line);
expect("the save notice still counts ids it cannot name", madeSavedLine(["made-x", "made-y"], []).includes("2"));

if (failures) {
	console.log(`\nverify-made-tiles: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-tiles: all green");
process.exit(0);
