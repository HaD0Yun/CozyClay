#!/usr/bin/env node
import { existsSync, readFileSync } from "node:fs";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

const app = readFileSync(new URL("../src/App.jsx", import.meta.url), "utf8");
const props = readFileSync(new URL("../src/props.jsx", import.meta.url), "utf8");
const room = readFileSync(new URL("../src/room.jsx", import.meta.url), "utf8");
const stageCharacters = readFileSync(new URL("../src/stage-characters.jsx", import.meta.url), "utf8");

// A colour picker streams a tint every drag frame: rebuilding the clone for each one re-bound the rig (playback,
// IK, contact radii) and froze the Studio for ~190 ms a value.
const cloneDeps = stageCharacters.match(/\}, \[modelId[^\]]*\]\);/)?.[0] ?? "";
expect("a new character tint does not rebuild the rig clone", cloneDeps !== "" && !cloneDeps.includes("tint"), cloneDeps || "clone memo not found");
expect(
	"the tint recolours the clay materials in place and asks for a frame",
	stageCharacters.includes("child.material.color.copy(") && stageCharacters.includes("[model, tint, partColoursEnabled, invalidate]"),
);
expect(
	"legacy per-mesh outline modules are removed",
	!existsSync(new URL("../src/cozy-clay-appearance.jsx", import.meta.url)) &&
		!existsSync(new URL("../src/cozy-clay-style.js", import.meta.url)),
);
expect(
	"renderers contain no hull or geometry edge attachments",
	![app, props, room].some((source) =>
		source.includes("CozyClayOutlines") ||
		source.includes("<Outlines") ||
		source.includes("<Edges"),
	),
);
// The screen-space ink of the off look (dualview.jsx EDGE_FRAGMENT) went with dualview.jsx: the viewport and every
// picture are the kernel's (cc-gpu finish.rs draws the look's lines).

if (failures) process.exit(1);
console.log("all screen-space NPR appearance checks PASS");
