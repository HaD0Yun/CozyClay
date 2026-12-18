#!/usr/bin/env node
// #1431: a disabled control says why beside itself and offers the fix; a new project starts with a figure.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { placeNear } from "../src/hint-placement.js";
import { hintFixFor } from "../src/disabled-hint-fixes.js";
import { frictionHintSeam, hintDisabledClick, setHintFixes } from "../src/friction-hint.js";
import { STARTER_FIGURE_KEY, markFreshProject, onFreshProject, shouldAddStarterFigure, starterFigureModel, starterFigureOff } from "../src/starter-figure.js";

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
assert.equal(hintFixFor("agent_send", { characters: [] }), null, "Send is never fixed for the author");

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
hintDisabledClick(element({ title: "Send (Enter)", "data-disabled-reason": "Type a message first" }, "agent_send"), "agent_send");
assert.equal(shown.at(-1).text, "Type a message first", "a stated reason wins over the action title");
assert.equal(shown.at(-1).fix, null);
removeFixes();
restore();

// The disabled Send and Add shot state their reasons; the hint is styled as one beside its control.
assert.match(source("src/workflow/AgentPanel.jsx"), /data-disabled-reason=\{composerDisabled \|\| !draft\.trim\(\) \? sendReason : undefined\}/);
assert.match(source("src/motion/timeline.jsx"), /data-fid="shot_add"[\s\S]{0,120}data-disabled-reason=\{shotCutDisabled \?/);
assert.match(source("src/styles.css"), /\.toast\.friction-hint-near \{/);
assert.match(source("src/shell/StudioShell.jsx"), /useHintFixes\(\);/);

// --- the starter figure: a project the user creates, its first scene, still empty ---
const fresh = { sceneId: "scene-1", castStyle: "hybrid" };
assert.equal(shouldAddStarterFigure({ fresh, activeSceneId: "scene-1", cast: [] }), true);
assert.equal(shouldAddStarterFigure({ fresh, activeSceneId: "scene-1", cast: [bot] }), false, "somebody is already there (the guest's walker)");
assert.equal(shouldAddStarterFigure({ fresh, activeSceneId: "scene-2", cast: [] }), false, "another scene is on screen by now");
assert.equal(shouldAddStarterFigure({ fresh: null, activeSceneId: "scene-1", cast: [] }), false, "no fresh project: an opened file keeps its cast");
assert.equal(shouldAddStarterFigure({ fresh, activeSceneId: "scene-1", cast: [], off: true }), false, "the QA harness's opt-out");
assert.equal(starterFigureModel("hybrid"), "x-bot-tpose", "the Cube figure, which Pose works on");
assert.equal(starterFigureModel("rig"), "x-bot-tpose");
assert.equal(starterFigureModel("capsule"), "proxy-figure");
const store = new Map([[STARTER_FIGURE_KEY, "off"]]);
assert.equal(starterFigureOff({ getItem: (key) => store.get(key) ?? null }), true);
assert.equal(starterFigureOff({ getItem: () => null }), false);
assert.equal(starterFigureOff({ getItem: () => { throw new Error("blocked"); } }), false);
const heard = [];
const stop = onFreshProject((value) => heard.push(value));
markFreshProject("scene-9", "capsule");
stop();
markFreshProject("scene-10", "rig");
assert.deepEqual(heard, [{ sceneId: "scene-9", castStyle: "capsule" }]);

// Only a project.new from the UI marks one; opening, restoring and starters never go through it.
const scenesDomain = source("src/domains/scenes.js");
assert.match(scenesDomain, /if \(choices\.origin === "ui"\) markFreshProject\(fresh\.activeSceneId, castStyle\)/);
assert.match(scenesDomain, /newProject\(args\.name, true, \{ castStyle: args\.castStyle, form: args\.form, origin: context\.origin \}\)/);
assert.equal((scenesDomain.match(/markFreshProject\(/g) ?? []).length, 1, "nothing else marks a fresh project");
// The guest's first project is the tour's stage (its cube, then the cafe): it gets no figure; later projects do.
const mount = source("src/guest-start-mount.jsx");
assert.ok(mount.includes("useStarterFigure(tourStage);") && mount.includes("tourStage.current = guest;"), "the guest's first project skips the starter figure");
assert.ok(source("src/starter-figure.js").includes("if (skipNext?.current) { skipNext.current = false; return; }"), "the skip covers one fresh project only");
assert.match(source("tools/qa-browser.mjs"), /cozyclay\.starter-figure\.v1/, "the QA harness's returning author opts out");

console.log("disabled hints and starter figure: all checks passed");
setTimeout(() => process.exit(0), 0);
