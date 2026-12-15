// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-source-rails.mjs
import assert from "node:assert/strict";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";
import { buildRail, railPoint } from "../src/camera-follow.js";

const b = await cameraBrowser();
const edit = "[data-testid=scene-edit-rail]";
const shots = `${savedScene}.shotDocument.shots`;
const { waitFor, afterPaint, drag } = b;
const savedAfter = previous => b.sample(shots, `JSON.stringify(value) !== ${JSON.stringify(JSON.stringify(previous))}`, 5000);
async function glide() {
	await b.evaluate("window.__railGlide = new Promise(resolve => window.addEventListener('cozyclay:editor-framed', () => resolve(true), {once:true})); true");
	await b.click(edit);
	await b.evaluate("window.__railGlide");
	await afterPaint();
}
function close(a, b) {
	assert.ok(Math.hypot(...["x", "y", "z"].map(axis => a.pos[axis] - b.pos[axis])) < 1e-5);
	for (const axis of ["yaw", "pitch", "fovDeg"]) assert.ok(Math.abs(a[axis] - b[axis]) < 1e-5, axis);
}
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1563, height: 1099, deviceScaleFactor: 1, mobile: false });
	const ready = "window.__cozyclay?.editorCam && document.querySelector('.shot-filmstrip canvas[data-frame]') && document.querySelector('.tl-crane-knob')";
	await waitFor(ready);
	await afterPaint();
	const original = await b.evaluate(shots);
	const current = await b.evaluate("window.__cozyclay.tlFrame");
	const index = original.findIndex(s => s.startFrame <= current && current <= s.endFrame);
	assert.ok(index >= 0, "the playhead starts inside a source shot");
	const { camera, startFrame, endFrame } = original[index];
	assert.ok(camera.keyedRail);
	const list = camera.craneHeight.points, i = Math.floor(list.length / 2), mark = list[i];
	const editor = await b.pose("editorCam"), view = await b.pose();
	await glide();
	close(await b.pose(), view);
	const rail = buildRail(camera.cameraRail), point = railPoint(rail, rail.length * mark.t);
	const xy = await b.evaluate(`(() => {
		const cam = window.__cozyclay.editorCam, rect = document.querySelector('.vp-main').getBoundingClientRect();
		const ndc = cam.position.clone().set(${point.x}, ${mark.height}, ${point.z}).project(cam);
		return {x:rect.x + (1 + ndc.x) * rect.width / 2, y:rect.y + (1 - ndc.y) * rect.height / 2};
	})()`);
	await drag(xy, 36, 28);
	const middle = await b.evaluate("window.__cozyclay.tlFrame");
	assert.ok(middle > startFrame && middle < endFrame, "the editor previews the selected mark");
	const bent = await savedAfter(original);
	assert.notDeepEqual(bent[index].camera.cameraRail, camera.cameraRail);
	assert.deepEqual(bent[index].cameraKeys, original[index].cameraKeys);
	for (const [j, shot] of original.entries()) if (j !== index) assert.deepEqual(shot, bent[j]);
	const moved = await b.pose();
	await b.evaluate("document.activeElement?.blur()");
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key: "z", code: "KeyZ", modifiers: 2, windowsVirtualKeyCode: 90 });
	await afterPaint();
	assert.deepEqual(await savedAfter(bent), original);
	const undone = await b.pose();
	assert.ok(Math.hypot(moved.pos.x - undone.pos.x, moved.pos.z - undone.pos.z) > .05);
	await glide();
	close(await b.pose("editorCam"), editor);
	const knob = await b.evaluate(`(() => {
		const r = document.querySelectorAll('.tl-shot-block')[${index}].querySelectorAll('.tl-crane-knob')[${i}].getBoundingClientRect();
		return {x:r.x + r.width / 2, y:r.y + r.height / 2};
	})()`);
	await drag(knob, 0, -18);
	await savedAfter(original);
	const raised = await b.pose();
	assert.ok(raised.pos.y > undone.pos.y + .1);
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), middle);
	await b.navigate(b.base);
	await waitFor(ready);
	await b.evaluate(`window.__cozyclay.setFrame(${middle})`);
	await waitFor(`window.__cozyclay.tlFrame === ${middle}`);
	await afterPaint();
	close(await b.pose(), raised);
	const looking = "document.querySelector('.dock-shot-look')?.getAttribute('aria-pressed') === 'true'";
	await b.change(looking, () => b.click(".dock-shot-look"));
	await glide();
	assert.equal(await b.evaluate(looking), false);
	await glide();
	assert.equal(await b.evaluate(looking), true);
	close(await b.pose(), raised);
	console.log("PASS frame rail, bend in 3D, preview, undo, restore editor, change height, reopen and return to shot view");
} finally {
	b.close();
}
