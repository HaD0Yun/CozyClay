// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-camera-cuts.mjs
import assert from "node:assert/strict";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const toggle = "[data-testid=scene-camera-cuts-toggle]";
const expanded = `document.querySelector('${toggle}')?.getAttribute('aria-expanded')`;
const painted = "document.querySelector('.shot-filmstrip canvas[data-frame]')";
const measure = () => b.evaluate(`(() => {
	const el = s => document.querySelector(s);
	const rect = s => el(s).getBoundingClientRect();
	const lane = rect('.tl-lane.shots');
	const row = rect('.tl-track.shots .tl-track-subrow');
	const rides = [...document.querySelectorAll('.tl-track.shots .tl-track-subrow.indent')].map(e => e.getBoundingClientRect());
	const key = rect('.tl-marker.cam');
	return {
		dock: rect('.v2-dock').height, cuts: row.height, images: document.querySelectorAll('.shot-filmstrip').length,
		timing: [row.width, lane.x, lane.width, rect('.tl-ruler-lane').width, el('.tl-ruler-lane').ariaValueNow],
		keys: document.querySelectorAll('.tl-marker.cam').length,
		handles: document.querySelectorAll('.tl-crane-knob').length,
		aligned: Math.abs(key.y + key.height / 2 - (rides[0].top + rides.at(-1).bottom) / 2) < 1.5,
		frames: rect('[data-fid=timeline_frames]').width,
		titles: [...document.querySelectorAll('.tl-shot-label')].filter(e => getComputedStyle(e).visibility === 'visible').length
	};
})()`);

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1776, height: 1236, deviceScaleFactor: 1, mobile: false });
	await b.waitFor(`${painted} && document.querySelector('.tl-crane-knob')`);
	// Keep a real mix of imported rails and individually editable keys. Remove
	// the first rail using the same control as the user, then reopen the scene.
	await b.change("document.querySelector('[data-testid=scene-shot-options]')", () => b.click(".tl-shot-block .tl-shot-label"));
	await b.click("[data-testid=scene-shot-options]");
	assert.ok(await b.evaluate("!!document.querySelector('.tl-camera-advanced:popover-open')"));
	await b.change("document.querySelector('.tl-marker.cam')", () => b.click(".tl-camera-advanced button.danger"));
	assert.equal(await b.evaluate("!!document.querySelector('.tl-camera-advanced:popover-open')"), false);
	await b.waitFor(`${savedScene}?.shotDocument.shots[0].camera.mode === 'keys'`);
	await b.navigate(b.base);
	await b.waitFor(`${painted} && document.querySelector('.tl-marker.cam') && document.querySelector('.tl-crane-knob')`);
	// Start with a tall dock so the stage can reclaim the space above it.
	await b.evaluate("document.querySelector('[data-testid=dock-resize-handle]').focus()");
	await b.change("document.querySelector('.v2-dock').offsetHeight > 300", async () => {
		for (const type of ["keyDown", "keyUp"]) {
			await b.send("Input.dispatchKeyEvent", { type, key: "End", code: "End", windowsVirtualKeyCode: 35 });
		}
	});
	const before = await measure();
	await b.change(`${expanded} === 'false'`, () => b.click(toggle));
	const folded = await measure();
	assert.ok(folded.cuts <= 30 && folded.cuts < before.cuts && folded.dock < before.dock);
	assert.deepEqual(folded.timing, before.timing);
	assert.equal(folded.images, 0);
	assert.equal(folded.titles, before.images);
	assert.equal(folded.keys, before.keys);
	assert.ok(before.handles > 0 && folded.handles === before.handles);
	assert.ok(folded.aligned && folded.frames > 0);
	await b.navigate(b.base);
	await b.waitFor(`${expanded} === 'false' && document.querySelector('.tl-marker.cam')`);
	assert.equal((await measure()).cuts, folded.cuts);
	await b.change(`${expanded} === 'true' && ${painted}`, () => b.click(toggle));
	assert.deepEqual(await measure(), before);
	console.log("PASS Camera Cuts folds vertically, keeps time, keys and titles, and restores the previous height");
} finally {
	b.close();
}
