#!/usr/bin/env node
// #1443: the first-step card: who sees it, where it goes, what ends it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { FIRST_STEP_ACTIONS, FIRST_STEP_KEY, firstStepDone, firstStepSpot, isOrbitDrag, markFirstStepDone, shouldShowFirstStep } from "../src/first-step.js";

const source = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

// Who: a first open that is not a guest's (the camera tutorial is theirs), once, with a figure on the stage.
assert.equal(shouldShowFirstStep({ firstOpen: true, guest: false, done: false, castCount: 1 }), true);
assert.equal(shouldShowFirstStep({ firstOpen: true, guest: true, done: false, castCount: 1 }), false, "a guest gets the camera tutorial instead");
assert.equal(shouldShowFirstStep({ firstOpen: false, guest: false, done: false, castCount: 1 }), false, "a returning author never sees it");
assert.equal(shouldShowFirstStep({ firstOpen: true, guest: false, done: true, castCount: 1 }), false, "closed once, closed for good");
assert.equal(shouldShowFirstStep({ firstOpen: true, guest: false, done: false, castCount: 0 }), false, "it waits for the starter figure it points at");

// Once per browser.
const store = new Map();
const storage = { getItem: (key) => store.get(key) ?? null, setItem: (key, value) => store.set(key, value) };
assert.equal(firstStepDone(storage), false);
markFirstStepDone(storage);
assert.equal(store.get(FIRST_STEP_KEY), "done");
assert.equal(firstStepDone(storage), true);
assert.equal(firstStepDone({ getItem: () => { throw new Error("blocked"); } }), false);
markFirstStepDone({ setItem: () => { throw new Error("blocked"); } });

// What ends it: an orbit is a drag of 6 px or more, not a click.
assert.equal(isOrbitDrag({ x: 100, y: 100 }, { x: 103, y: 102 }), false);
assert.equal(isOrbitDrag({ x: 100, y: 100 }, { x: 106, y: 100 }), true);
assert.equal(isOrbitDrag(null, { x: 300, y: 300 }), false);
assert.deepEqual(FIRST_STEP_ACTIONS, { orbit: 1, pose: 2, agent: 3 });

// Where: right of the figure (the centre of the open viewport), about chest height, inside the open area.
const area = { left: 270, right: 1140, top: 40, bottom: 650 };
assert.deepEqual(firstStepSpot(area, { width: 236, height: 130 }), { left: 815, top: 284 });
const narrow = firstStepSpot({ left: 0, right: 400, top: 0, bottom: 300 }, { width: 236, height: 130 });
assert.ok(narrow.left + 236 <= 400 - 12 && narrow.top + 130 <= 300 - 12, JSON.stringify(narrow));

// Wiring: GuestStart shows it on a non-guest first open; the old checklist stays off; the QA harness opts out.
const mount = source("src/guest-start-mount.jsx");
assert.match(mount, /shouldShowFirstStep\(\{ firstOpen: first\.open, guest: first\.guest/);
assert.match(mount, /<FirstStepCard onClose=/);
assert.doesNotMatch(source("src/App.jsx"), /<FirstSuccessGuide[^>]*open=\{true\}/, "the #1131 checklist does not come back");
assert.match(source("tools/qa-browser.mjs"), /cozyclay\.first-step\.v1/);
const card = source("src/first-step-card.jsx");
assert.match(card, /const MODE = "first_step";/, "it reports the schema's first_step mode");
assert.match(source("src/analytics-strict.js"), /"guide:opened": \{ mode: oneOf\("animation", "camera", "demo", "first_step"\) \}/);

console.log("first step: all checks passed");
setTimeout(() => process.exit(0), 0);
