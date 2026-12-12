#!/usr/bin/env node

// The blocking frame is the only thing that tells an AI how far away the
// subject is. The stage has no walls, so every depth cue it carries is one we
// put there on purpose: the grid's converging cells, the floor's distance
// shading and contact shadow, and a horizon the fog does not eat.
//
// Each of those was absent, and each went absent for a defensible reason
// (chrome belongs in the viewport; an unlit deck is cheap; a fogged horizon is
// tidy). These checks pin the reasons back to the surface that needs them, so
// a future cleanup cannot quietly flatten the deliverable again.

import { readFileSync } from "node:fs";
import { composePrompt, deriveShot } from "../src/shot.js";
import { WORLD_SCALES } from "../src/world-scale.js";

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};

// The studio source spans App.jsx and app-stage.jsx (module-level extraction); pin against both.
const app = readFileSync(new URL("../src/App.jsx", import.meta.url), "utf8")
	+ readFileSync(new URL("../src/app-stage.jsx", import.meta.url), "utf8");
const look = readFileSync(new URL("../src/stage-lighting.js", import.meta.url), "utf8");

/* --- the grid is baked into the deck, not floated over it ----------------- */

expect("no floating grid helper is layered over the deck", !app.includes("new THREE.GridHelper"));

/* --- the exported frame keeps a horizon ------------------------------------ */

// Both fog bounds stay inside the shot camera's far plane (100 m in the room);
// past it the deck is clipped mid-fade and the horizon never resolves.
expect("the room keeps its 55-95 m export horizon and 100 m far plane", WORLD_SCALES.room.horizon.near === 55 && WORLD_SCALES.room.horizon.far === 95 && WORLD_SCALES.room.cameraFar === 100);
// the capture's fog is the kernel's (crate cc-gpu capture.rs: haze's own range, else the room's export horizon)
const capture = readFileSync(new URL("../native/kernel/crates/cc-gpu/src/capture.rs", import.meta.url), "utf8");
expect(
	"the capture pushes the fog back to the export horizon unless haze brings its own range",
	capture.includes("(near.unwrap_or(horizon.0), far.unwrap_or(horizon.1))") &&
	"the viewport fog is untouched",
	// Clay stage keeps its tuned values; grid view swaps to the void fog whose
	// far plane also sits below CAPTURE_FOG_NEAR, so the capture trick holds.
	look.includes("base = neutral ? GRID_FOG : themed ? { near: 18, far: 54 } : hazeRange(0)") && look.includes("near: Math.min(base.near, haze.near), far: Math.min(base.far, haze.far)"),
);

/* --- the AI is told to read the grid, not draw it -------------------------- */

const shot = deriveShot({ x: 0, y: 1.6, z: 3 }, { x: 0, z: 0, rot: 0 }, (45 * Math.PI) / 180);
const prompt = composePrompt({
	shot,
	subjects: [{ description: "a young woman in a tan coat", posePhrase: "" }],
	environment: "a sunlit modern living room",
	style: "35mm film look",
});
expect("the prompt explains the grid encodes distance", /grid is a measuring aid/i.test(prompt), prompt.slice(0, 120));
expect("the prompt forbids drawing the grid", /do NOT draw the grid itself/i.test(prompt));
expect("the grid joins the do-not-reproduce list", /measurement grid/i.test(prompt));

const sheeted = composePrompt({
	shot,
	subjects: [{ description: "a young woman in a tan coat", posePhrase: "" }],
	environment: "a sunlit modern living room",
	style: "35mm film look",
	hasCharSheet: true,
	hasEnvSheet: true,
});
expect("sheet mode still carries the grid instruction", /do NOT draw the grid itself/i.test(sheeted));
expect("sheet mode drops the preset subject and environment text", !sheeted.includes("tan coat") && !sheeted.includes("sunlit modern living room"));


if (failures) process.exit(1);
console.log("blocking-frame depth checks PASS");
