#!/usr/bin/env node
// Clicks that are legitimate no-ops say why, beside the control (src/control-hints.js, #1435): the viewport tool that
// is already on, and a crane-strip click outside the follow range or on a full graph. ui:dead_click no_effect was led
// by tool_move, tool_rotate and camera_key_add.
import "./english.mjs";
import { readFileSync } from "node:fs";
import { frictionHintSeam } from "../src/friction-hint.js";
import { clickTool, craneClickRefusal } from "../src/control-hints.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
let clock = 0;
const hints = [];
const restore = frictionHintSeam({ capture: (text, anchor) => hints.push({ text, anchor }), clock: () => clock });
const button = { id: "button" };

{
	let picked = 0;
	clickTool({ id: "rotate", active: false, pick: () => { picked += 1; } }, button, "scene");
	expect("a tool that is off is picked, with no hint", picked === 1 && hints.length === 0);
	clickTool({ id: "move", active: true, pick: () => { picked += 1; } }, button, "scene");
	expect("the tool already on is not picked again", picked === 1);
	expect("...and says how to use it, beside the button", hints.length === 1 && /select an object/i.test(hints[0].text) && hints[0].anchor === button, JSON.stringify(hints));
	clock += 5000;
	clickTool({ id: "move", active: true, pick() {} }, button, "camera");
	expect("camera mode names the camera", /camera/i.test(hints.at(-1).text));
	const before = hints.length;
	clickTool({ id: "move", active: false, refused: "Select a character", pick: () => { picked += 1; } }, button, "scene");
	expect("a refused tool is neither picked nor hinted here (its disabled click hint covers it)", picked === 1 && hints.length === before);
}

{
	const shot = (points = 3) => ({ startFrame: 100, endFrame: 196, camera: { craneHeight: { points: Array.from({ length: points }, (_, i) => ({ t: i / (points - 1), height: 1 })) } } });
	const range = { start: 24, end: 72 };
	const outside = craneClickRefusal(shot(), 10, range);
	expect("a click before the follow range names its frames in timeline numbers", /124–172/.test(outside ?? ""), outside);
	expect("a click inside the range on a graph with room is allowed", craneClickRefusal(shot(), 48, range) === null);
	const full = craneClickRefusal(shot(8), 48, range);
	expect("a full graph (8 points) refuses a click between points and says how to free one", /8/.test(full ?? "") && /Remove point/.test(full ?? ""), full);
	expect("a full graph still lets a click pick the point it lands on", craneClickRefusal(shot(8), 24 + (1 / 7) * 48, range) === null);
}

// The two doors use the module.
const toolbar = readFileSync(new URL("../src/shell/ViewportToolbar.jsx", import.meta.url), "utf8");
const timeline = readFileSync(new URL("../src/motion/timeline.jsx", import.meta.url), "utf8");
expect("the viewport tools click through clickTool", toolbar.includes("clickTool(tool, event.currentTarget, workflowMode)"));
expect("the crane strip asks craneClickRefusal before adding a point", timeline.includes("craneClickRefusal(shot, frameInShot, range)"));

restore();
if (failures) { console.error(`${failures} failure(s)`); process.exit(1); }
console.log("control-hints: all checks passed");
