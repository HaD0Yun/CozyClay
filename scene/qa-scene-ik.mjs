// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-scene-ik.mjs
// Drag the projected wrist through the actual viewport controls.
import assert from "node:assert/strict";
import { restoreCast, cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const ready = "window.__cozyclay?.editorCam && document.querySelector('.shot-filmstrip canvas[data-frame]')";
const doc = savedScene;
const keys = `(${doc}.stage.characters[0]?.ikEdits?.keys ?? [])`;
const { afterPaint, waitFor, drag, key } = b;
const saved = count => b.sample(keys, `value.length === ${count}`, 6000);
async function poseMode() {
	await waitFor(ready);
	await key("2");
	await b.sample("window.__cozyclay?.editorCam && window.__cozyclay?.ikChains?.has('leftHand')", "value", 12000);
	await afterPaint();
}
const hand = () => b.evaluate(`(() => {
	const { editorCam, ikChains } = window.__cozyclay;
	const joint = ikChains.get("leftHand").bones[2], position = joint.getWorldPosition(joint.position.clone());
	const p = position.clone().project(editorCam), rect = document.querySelector(".vp-main").getBoundingClientRect();
	return { world: position.toArray(), x: rect.x + (1 + p.x) * rect.width / 2, y: rect.y + (1 - p.y) * rect.height / 2 };
})()`);
const distance = (a, b) => Math.hypot(...a.world.map((value, index) => value - b.world[index]));
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1563, height: 1099, deviceScaleFactor: 1, mobile: false });
	await waitFor(ready);
	assert.equal(await b.evaluate(doc + ".stage.characters.length"), 0, "no forced character");
	await key("3");
	await waitFor("document.querySelector('.app[data-workflow-mode=camera]')");
	await b.change("document.querySelector('[data-tool=scale]')", () => b.click('[data-node-id^="object:"] .hierarchy-row'));
	assert.ok(await b.evaluate("!!document.querySelector('.scene-shot-frame')"), "choosing a prop keeps the shot view");
	await key("1");
	await waitFor("document.querySelector('.app[data-workflow-mode=scene]') && !document.querySelector('.scene-shot-frame')");
	assert.ok(await b.evaluate(`!!document.querySelector('[data-node-id^="object:"][aria-selected=true]')`), "returning keeps the prop selected");
	await b.change("document.querySelector('[data-testid=lens-value]')", () => b.click('[data-node-id=camera] .hierarchy-row'));
	await key("1");
	await key("2");
	assert.equal(await b.evaluate("document.querySelector('.app').dataset.workflowMode"), "scene", "a shortcut never creates a character");
	await restoreCast(b);
	await b.click('[data-node-id="character:char-1"] .hierarchy-row');
	await poseMode();
	assert.equal(await b.evaluate(`document.querySelectorAll('[data-mode=motion], [data-mode=sculpt], [data-fid=pose_fill], [data-testid=poser-tool], .agent-panel').length`), 0);
	const before = await hand(), frame = await b.evaluate("window.__cozyclay.tlFrame");
	const shots = await b.evaluate(doc + ".shotDocument.shots");
	assert.deepEqual(await b.evaluate(keys), []);
	await drag(before, 60, -110);
	const edit = await saved(1);
	assert.equal(edit[0].frame, frame);
	assert.ok(Object.keys(edit[0].tracks).length > 0);
	const after = await hand();
	assert.ok(distance(before, after) > 0.025, "drag moved the wrist");
	await key("z", 2);
	await saved(0);
	assert.ok(distance(before, await hand()) < 0.002, "undo restored the wrist");
	await key("z", 10);
	assert.deepEqual(await saved(1), edit);
	assert.ok(distance(after, await hand()) < 0.002, "redo restored the edit");
	await b.navigate(b.base);
	await poseMode();
	assert.deepEqual(await b.evaluate(keys), edit);
	assert.ok(distance(after, await hand()) < 0.002, "restore after reload");
	await b.evaluate(`window.__cozyclay.setFrame(${frame + 8})`);
	await afterPaint();
	await key("k");
	const keyed = await saved(2);
	assert.equal(keyed[1].frame, frame + 8);
	assert.ok(Object.keys(keyed[1].tracks).length > Object.keys(edit[0].tracks).length, "K keys the whole body");
	// The other key's ghost is drawn for the built-in body too, whose own meshes are hidden under the block figure.
	assert.ok(await b.evaluate(`(() => {
		let root = window.__cozyclay.rigA;
		while (root.parent) root = root.parent;
		let meshes = 0;
		root.getObjectByName("pose-key-ghosts").traverseVisible((node) => { if (node.isMesh) meshes += 1; });
		return meshes;
	})()`) > 0, "ghosts are visible");
	// Dragging a key across several frames is one undo step.
	const dot = await b.evaluate(`(() => {
		const dots = [...document.querySelectorAll(".tl-track.ik .tl-marker")].map((node) => node.getBoundingClientRect()).filter((r) => r.width);
		const last = dots.sort((p, q) => p.x - q.x).at(-1);
		return last && { x: last.x + last.width / 2, y: last.y + last.height / 2 };
	})()`);
	assert.ok(dot, "the key is on the Body lane");
	await drag(dot, 60, 0);
	await b.sample(keys, `value.length === 2 && value[1].frame > ${frame + 8}`);
	await key("z", 2);
	assert.deepEqual(await b.sample(keys, `value[1]?.frame === ${frame + 8}`), keyed);
	// Escape lets go of a grabbed handle first and leaves Pose mode only after that.
	await drag(await hand(), 0, 0);
	await b.escape();
	await afterPaint();
	assert.equal(await b.evaluate("document.querySelector('.app').dataset.workflowMode"), "pose", "Escape first lets go of the handle");
	await b.evaluate(`window.__cozyclay.setFrame(${frame + 8})`);
	await afterPaint();
	await key("k", 8);
	assert.deepEqual(await saved(1), edit);
	assert.deepEqual(await b.evaluate(doc + ".shotDocument.shots"), shots, "pose editing leaves camera rails untouched");
	await key("3");
	await key("2");
	await waitFor("document.querySelector('.app[data-workflow-mode=pose]')");
	assert.equal(await b.evaluate(doc + ".stage.characters.length"), 1, "switching modes keeps the existing rig");
	assert.equal(await b.evaluate(`performance.getEntriesByType('resource').filter(r => /\\/(agent|oauth)\\/|\\.onnx|ort-wasm|compile-worker|network-worker/.test(r.name)).length`), 0);
	console.log("PASS manual IK, undo, redo, reload, key and unkey with the camera rail intact");
} finally {
	b.close();
}
