#!/usr/bin/env node
import assert from "node:assert/strict";
import { buildHierarchyNodes } from "../src/hierarchy-model.js";
import { createCharacterEntry } from "../src/scenes.js";
import { characterRows } from "../src/scene-node/use-cast.js";

const proxy = createCharacterEntry({ id: "proxy", model: "proxy-figure", posture: "sit" });
const tree = buildHierarchyNodes([], [proxy]);
const row = tree[0].children.find(node => node.id === "characters").children[0];
assert.equal(row.kind, "character");
assert.equal(row.children, undefined);

const render = characters => characterRows(characters, { tlFrame: 0, shots: [], partColoursEnabled: false, partColoursMode: "shaded" });
const views = render([proxy, createCharacterEntry({ id: "rig" })]);
assert.equal(Object.hasOwn(views[0], "url"), false);
assert.equal(Object.hasOwn(views[0], "onRig"), false);
assert.equal(views[0].posture, "sit");
assert.equal(views[0].model, "proxy-figure");
assert.equal(views[0].pickId, "proxy");
assert.equal(views[1].pickId, "rig");
assert.equal(views[1].model, "y-bot-tpose");
assert.equal(typeof views[1].onRig, "function");
assert.equal(render([{ ...proxy, hidden: true }]).length, 0);
console.log("PASS proxy hierarchy has no rig; render mapping carries posture without URL/onRig");

// Untinted block figures are drawn in different default colours, by their place in the cast;
// a tint of their own wins, and the default is never written into the entry.
const { defaultCharacterColour } = await import("../src/stage-startup-defaults.js");
const { NEW_CHARACTER_MODEL: TRACK_RIG } = await import("../src/scenes.js");
const figure = (id, extra = {}) => createCharacterEntry({ id, model: TRACK_RIG, ...extra });
const cast = [figure("a"), figure("b"), figure("c"), figure("d", { tint: "#123456" })];
const drawn = render(cast);
const bodies = drawn.slice(0, 3).map(v => v.colour ?? "blockout");
assert.equal(new Set(bodies).size, 3, `three untinted figures, three colours: ${bodies}`);
assert.equal(drawn[0].colour, null, "the first keeps today's blockout grey");
assert.equal(new Set(drawn.slice(0, 3).map(v => v.tint)).size, 3, "the swatch tints differ too");
assert.equal(drawn[3].colour, "#123456");
assert.equal(drawn[3].tint, "#123456");
assert.deepEqual(render(cast).map(v => v.colour), drawn.map(v => v.colour), "the same cast draws the same colours again");
assert.equal(cast.some((entry, i) => i < 3 && entry.tint != null), false, "no default is written into an entry");
const untinted = render([cast[0], cast[1], cast[2], { ...cast[3], tint: null }]);
assert.notEqual(untinted[3].colour, "#123456", "removing the tint returns a default");
assert.ok(untinted[3].colour, "a fourth untinted figure still gets a default colour");
assert.equal(defaultCharacterColour({ model: "proxy-figure" }, 2), null, "other models keep their old defaults");
console.log(`PASS untinted block figures: ${bodies.join(", ")}; a tint of their own wins; nothing saved`);
