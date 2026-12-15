// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-scene-ik.mjs
// Drag the projected wrist through the actual viewport controls.
import assert from "node:assert/strict";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";
import { SCENES_STORAGE_KEY } from "../src/scenes.js";

const b = await cameraBrowser();
const ready = "window.__cozyclay?.editorCam && document.querySelector('.shot-filmstrip canvas[data-frame]')";
const doc = `JSON.parse(localStorage['${SCENES_STORAGE_KEY}']).scenes[0]`;
const keys = `(${doc}.stage.characters[0]?.ikEdits?.keys ?? [])`;
const settle = () => b.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
async function waitFor(condition) {
	await b.arm(condition);
	await b.settled();
}
async function drag({ x, y }, dx, dy) {
	await b.mouse("mouseMoved", { x, y });
	await b.mouse("mousePressed", { x, y, button: "left", buttons: 1, clickCount: 1 });
	for (let i = 1; i <= 6; i++) {
		await b.mouse("mouseMoved", { x: x + dx * i / 6, y: y + dy * i / 6, button: "left", buttons: 1 });
	}
	await b.mouse("mouseReleased", { x: x + dx, y: y + dy, button: "left", buttons: 0, clickCount: 1 });
	await settle();
}

async function key(letter, modifiers = 0) {
	await b.evaluate("document.activeElement?.blur()");
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", {
		type, key: letter, code: (/\d/.test(letter) ? "Digit" : "Key") + letter.toUpperCase(), modifiers, windowsVirtualKeyCode: letter.toUpperCase().charCodeAt(0),
	});
	await settle();
}
// Autosave writes to this tab's localStorage, which does not emit a storage event here.
const saved = condition => b.evaluate(`new Promise((resolve, reject) => {
	const start = performance.now();
	function check() {
		const rows = ${keys};
		if (${condition}) resolve(rows);
		else if (performance.now() - start > 6000) reject(new Error('Pose was not saved: ' + JSON.stringify(rows.map(row => row.frame))));
		else requestAnimationFrame(check);
	}
	check();
})`);
async function poseMode() {
	await waitFor(ready);
	await b.click("[data-mode=pose]");
	await b.evaluate(`new Promise((resolve, reject) => {
		const start = performance.now();
		function check() {
			if (window.__cozyclay?.poserCam && window.__cozyclay?.ikChains?.has('leftHand')) resolve(true);
			else if (performance.now() - start > 12000) reject(new Error("Rig never mounted"));
			else requestAnimationFrame(check);
		}
		check();
	})`);
	await settle();
}
const hand = () => b.evaluate(`(() => {
	const { poserCam, ikChains } = window.__cozyclay;
	const joint = ikChains.get("leftHand").bones[2], position = joint.getWorldPosition(joint.position.clone());
	const p = position.clone().project(poserCam), rect = document.querySelector(".vp-main").getBoundingClientRect();
	return { world: position.toArray(), x: rect.x + (1 + p.x) * rect.width / 2, y: rect.y + (1 - p.y) * rect.height / 2 };
})()`);
const distance = (a, b) => Math.hypot(...a.world.map((value, index) => value - b.world[index]));
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1563, height: 1099, deviceScaleFactor: 1, mobile: false });
	await waitFor(ready);
	assert.equal(await b.evaluate(doc + ".stage.characters.length"), 0, "no forced character");
	await key("3");
	await waitFor("document.querySelector('.app[data-workflow-mode=camera]')");
	await key("1");
	await waitFor("document.querySelector('.app[data-workflow-mode=scene]')");
	await poseMode();
	assert.equal(await b.evaluate(`document.querySelectorAll('[data-mode=motion], [data-mode=sculpt], [data-fid=pose_fill], [data-testid=poser-tool], .agent-panel').length`), 0);
	const before = await hand(), frame = await b.evaluate("window.__cozyclay.tlFrame");
	const shots = await b.evaluate(doc + ".shotDocument.shots");
	assert.deepEqual(await b.evaluate(keys), []);
	await drag(before, 60, -110);
	const edit = await saved("rows.length === 1");
	assert.equal(edit[0].frame, frame);
	assert.ok(Object.keys(edit[0].tracks).length > 0);
	const after = await hand();
	assert.ok(distance(before, after) > 0.025, "drag moved the wrist");
	await key("z", 2);
	await saved("rows.length === 0");
	assert.ok(distance(before, await hand()) < 0.002, "undo restored the wrist");
	await key("z", 10);
	assert.deepEqual(await saved("rows.length === 1"), edit);
	assert.ok(distance(after, await hand()) < 0.002, "redo restored the edit");
	await b.navigate(b.base);
	await poseMode();
	assert.deepEqual(await b.evaluate(keys), edit);
	assert.ok(distance(after, await hand()) < 0.002, "restore after reload");
	await b.evaluate(`window.__cozyclay.setFrame(${frame + 8})`);
	await settle();
	await key("k");
	const keyed = await saved("rows.length === 2");
	assert.equal(keyed[1].frame, frame + 8);
	assert.ok(Object.keys(keyed[1].tracks).length > Object.keys(edit[0].tracks).length, "K keys the whole body");
	await key("k", 8);
	assert.deepEqual(await saved("rows.length === 1"), edit);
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
