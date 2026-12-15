// Shot tools must stay reachable from the timeline, including when the
// selected cut changes after a split. Use real presses from a fresh tab.
import assert from "node:assert/strict";
import { cameraBrowser } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
const shots = "document.querySelectorAll('.tl-shot-block')";
const menu = ".tl-camera-advanced:popover-open";
async function options() {
	if (!await b.evaluate("!!document.querySelector('" + menu + "')")) {
		await b.click("[data-testid=scene-shot-options]");
	}
	assert.ok(await b.evaluate("!!document.querySelector('" + menu + "')"));
}
try {
	await b.arm(shots + ".length === 3 && window.__cozyclay?.editorCam");
	await b.settled();
	await b.click(".tl-shot-block:not(:has(~ .tl-shot-block)) .tl-shot-label");
	await options();
	assert.ok(await b.evaluate("document.querySelector('.scene-shot-actions button').disabled"), "full timeline");
	await b.change(shots + ".length === 2", () => b.click("[data-fid=shot_delete]"));
	await b.click(".tl-shot-block .tl-shot-label");
	await options();
	await b.change(shots + ".length === 3", () => b.click(".scene-shot-actions button:not([data-fid])"));
	await b.escape();
	await b.change("window.__cozyclay.tlFrame === 100 && !document.querySelector('[data-testid=sequencer-cut]').disabled", () =>
		b.evaluate("window.__cozyclay.setFrame(100)"));
	await b.change(shots + ".length === 4", () => b.click("[data-testid=sequencer-cut]"));
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), 100);
	console.log("PASS delete, duplicate into the free range, split at the playhead");
} finally { b.close(); }
