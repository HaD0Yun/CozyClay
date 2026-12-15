#!/usr/bin/env node
import "./english.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { placeNear } from "../src/hint-placement.js";
import { hintFixFor } from "../src/disabled-hint-fixes.js";
import { frictionHintSeam, hintDisabledClick, setHintFixes } from "../src/friction-hint.js";

const source = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

// --- placement: under the control, centred, inside the window; above it when the bottom has no room ---
const view = { width: 1280, height: 800 };
const tab = { left: 600, top: 10, width: 80, height: 28, bottom: 38, right: 680 };
assert.deepEqual(placeNear(tab, { width: 200, height: 40 }, view), { left: 540, top: 46, side: "below" }, "under the Pose tab, centred on it");
const send = { left: 1240, top: 760, width: 28, height: 28, bottom: 788, right: 1268 };
const above = placeNear(send, { width: 220, height: 40 }, view);
assert.equal(above.side, "above", "a control at the bottom of the window gets its hint above");
assert.equal(above.top, 760 - 8 - 40);
assert.equal(above.left, 1280 - 220 - 8, "and the hint stays inside the window");
assert.equal(placeNear({ left: 0, top: 10, width: 20, height: 20, bottom: 30 }, { width: 200, height: 30 }, view).left, 8, "never off the left edge");

// --- the fixes the Studio offers ---
const bot = { id: "a", model: "x-bot-tpose" }, capsule = { id: "c", model: "proxy-figure" };
assert.equal(hintFixFor("mode_pose", { characters: [] })?.id, "add_figure_pose", "Pose with nobody posable: add a figure, then pose");
assert.equal(hintFixFor("mode_pose", { characters: [capsule] })?.id, "add_figure_pose", "a capsule cannot be posed: the fix is still a figure");
assert.match(hintFixFor("tool_ik", { characters: [] })?.label, /Add a figure/);
assert.equal(hintFixFor("mode_pose", { characters: [bot, { id: "b", model: "x-bot-tpose" }] }), null, "two figures to choose from: no one-click fix");
assert.equal(hintFixFor("shot_add", { workflowMode: "pose" })?.id, "stage", "Add shot in Pose: back to Stage");
assert.equal(hintFixFor("shot_add", { workflowMode: "scene" }), null, "path drawing in Stage: the reason alone");

// --- friction-hint: the reason and the fix reach the hint, anchored on the control ---
const shown = [];
const restore = frictionHintSeam({ capture: (text, anchor, fix) => shown.push({ text, anchor, fix }), clock: () => 0 });
const removeFixes = setHintFixes((control) => (control === "mode_pose" ? { label: "Add a figure", run: () => {} } : null));
const element = (attributes, fid) => ({
	getAttribute: (name) => attributes[name] ?? null,
	closest: (selector) => (selector.includes("data-fid") ? { fid } : null),
});
hintDisabledClick(element({ title: "Capsule figures have no rig - Pose mode works on rigged characters only." }, "mode_pose"), "mode_pose");
assert.equal(shown.at(-1).fix?.label, "Add a figure", "the Studio's fix rides with the hint");
assert.deepEqual(shown.at(-1).anchor, { fid: "mode_pose" }, "anchored on the clicked control, not the bottom of the screen");
hintDisabledClick(element({ title: "Split", "data-disabled-reason": "Select a shot first" }, "shot_split"), "shot_split");
assert.equal(shown.at(-1).text, "Select a shot first", "a stated reason wins over the action title");
assert.equal(shown.at(-1).fix, null);
removeFixes();
restore();

assert.match(source("src/motion/timeline.jsx"), /data-fid="shot_add"[\s\S]{0,120}data-disabled-reason=\{shotCutDisabled \?/);
assert.match(source("src/styles.css"), /\.toast\.friction-hint-near \{/);
assert.match(source("src/shell/StudioShell.jsx"), /useHintFixes\(\);/);
console.log("PASS disabled controls provide contextual hints");
