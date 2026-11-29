#!/usr/bin/env node
// Real Studio acceptance of shot-look and the Workflow player embed: author
// Shot A, edit Shot B, return to A, leave shot-look, then open the embed.
// Every asynchronous assertion is subscribed before the action that triggers it.
import assert from "node:assert/strict";
import { cameraBrowser, assertPose } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
const shown = (selector) => `(() => { const element = document.querySelector(${JSON.stringify(selector)}); return !!element && !element.hidden && element.offsetParent !== null; })()`;
const documentShots = async () => {
	const text = await b.evaluate("window.__cozyclayProject.export('Camera QA')");
	const project = JSON.parse(text);
	const scene = project.scenes.scenes.find((entry) => entry.id === "camera-qa");
	return scene.shotDocument.shots;
};
const fly = async (dx, dy) => {
	const before = await b.pose();
	const point = await b.centre(".stage canvas");
	await b.mouse("mouseMoved", { ...point });
	await b.change("document.pointerLockElement === document.querySelector('.stage canvas')", () => b.mouse("mousePressed", { ...point, button: "right", buttons: 2, clickCount: 1 }));
	const target = { x: point.x + dx, y: point.y + dy };
	await b.change(`Math.abs(window.__cozyclay.shotCam.rotation.y - ${before.yaw}) > 0.01`, () => b.mouse("mouseMoved", { ...target, button: "right", buttons: 2 }));
	await b.change("document.pointerLockElement === null", () => b.mouse("mouseReleased", { ...target, button: "right", buttons: 0, clickCount: 1 }));
	return b.pose();
};

try {
	await b.seed();
	assert.equal(await b.evaluate("window.__cozyclay.playMode"), false);
	assert.equal(await b.evaluate("document.querySelectorAll('.pane-tabs').length"), 0);
	assert.equal(await b.evaluate(shown(".vp-look-through")), true);
	// Taken before shot-look so the last group can prove shot edits leave it alone.
	const editorPose = await b.pose("editorCam");

	await b.change("window.__cozyclay.tlFrame === 12", () => b.evaluate("window.__cozyclay.scrub(12)"));
	await b.change("window.__cozyclay.lookThroughShot === true", () => b.click(".vp-look-through"));
	assert.equal(await b.evaluate("window.__cozyclay.preview"), false);
	assert.equal(await b.evaluate("window.__cozyclay.playing"), false);
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), 12, "opening shot-look keeps a parked playhead");
	assert.equal(await b.evaluate("window.__cozyclay.activeCam === window.__cozyclay.shotCam"), true);
	assert.equal(await b.evaluate(shown(".vp-look-through-exit")), true);
	assert.equal(await b.evaluate(shown(".vp-shot-preview")), false);
	assert.equal(await b.evaluate(shown(".vp-inset")), true);
	console.log("PASS look-through is an editable shot view, not the player; playhead and playback stay parked");

	const framedA = await fly(80, 24);
	await b.change("document.querySelectorAll('.tl-marker.cam').length > 1", () => b.click('[aria-label="Add camera key in Shot A"]'));
	const savedA = (await documentShots()).find((shot) => shot.id === "shot-a");
	assert.equal(savedA.cameraKeys.length, 1);
	assertPose(savedA.cameraKeys[0].framing, framedA, "Shot A's key saves the flown lens");
	console.log("PASS a right-drag in Shot A moves the recording camera, and the key strip keeps the new framing");

	const shotBLabel = ".tl-shot-block:has([aria-label=\"Add camera key in Shot B\"]) .tl-shot-label";
	await b.change("window.__cozyclay.tlFrame === 48 && Math.abs(window.__cozyclay.shotCam.rotation.y - (-0.45)) < 1e-5", () => b.click(shotBLabel));
	assert.equal(await b.evaluate("window.__cozyclay.lookThroughShot"), true);
	const framedB = await fly(-65, -18);
	await b.change("document.querySelectorAll('.tl-marker.cam').length > 2", () => b.click('[aria-label="Add camera key in Shot B"]'));
	const shots = await documentShots();
	assert.deepEqual(shots.find((shot) => shot.id === "shot-a"), savedA, "editing Shot B cannot change Shot A");
	const newKeyB = shots.find((shot) => shot.id === "shot-b").cameraKeys.find((key) => key.id !== "key-b");
	assertPose(newKeyB.framing, framedB, "Shot B's new key saves the flown lens");

	await b.change(`window.__cozyclay.tlFrame === 0 && Math.abs(window.__cozyclay.shotCam.rotation.y - (${framedA.yaw})) < 1e-5`, () => b.click(".tl-shot-block .tl-shot-label"));
	assertPose(await b.pose(), framedA, "returning to Shot A restores its framing");
	assertPose(await b.pose("editorCam"), editorPose, "shot edits never move the free camera");
	console.log("PASS A saved, B edited and saved, A framing preserved in data and in the live camera");

	await b.change("window.__cozyclay.lookThroughShot === false", () => b.click(".vp-look-through-exit"));
	assert.equal(await b.evaluate("window.__cozyclay.activeCam === window.__cozyclay.editorCam"), true);
	assert.equal(await b.evaluate(shown(".vp-shot-preview")), true);
	console.log("PASS the on-screen Shot camera indicator returns to the free camera and restores the monitor");

	await b.change("window.__cozyclay.lookThroughShot === true", () => b.click(".vp-look-through"));
	await b.change("window.__cozyclay.lookThroughShot === false", () => b.escape());
	assert.equal(await b.evaluate("document.pointerLockElement === null"), true);
	assert.equal(await b.evaluate("window.__cozyclay.activeCam === window.__cozyclay.editorCam"), true);
	assert.equal(await b.evaluate(shown(".vp-shot-preview")), true);
	assert.equal(await b.evaluate("window.__cozyclay.playing"), false);
	console.log("PASS Escape leaves shot-look, restores the free camera and the monitor, playback stays paused");

	await b.navigate(new URL("/app/?embed=playview", b.base));
	await b.ready();
	assert.equal(await b.evaluate("!!(globalThis.playMode && window.__cozyclay.preview && window.__cozyclay.lookThroughShot)"), true);
	assert.equal(await b.evaluate(shown(".viewport-titlebar")), false);
	assert.equal(await b.evaluate(shown(".vp-inset")), false);
	assert.equal(await b.evaluate(shown(".vp-shot-preview")), false);
	assert.equal(await b.evaluate("document.querySelectorAll('.vp-look-through-exit').length"), 0);
	const embedPose = await b.pose();
	const point = await b.centre(".stage canvas");
	await b.mouse("mousePressed", { ...point, button: "right", buttons: 2, clickCount: 1 });
	await b.mouse("mouseMoved", { x: point.x + 70, y: point.y + 20, button: "right", buttons: 2 });
	await b.mouse("mouseReleased", { x: point.x + 70, y: point.y + 20, button: "right", buttons: 0, clickCount: 1 });
	await b.escape();
	assert.equal(await b.evaluate("document.pointerLockElement === null"), true);
	assert.equal(await b.evaluate("globalThis.playMode"), true);
	assertPose(await b.pose(), embedPose, "the Workflow player cannot fly the recording camera");
	console.log("PASS the embed stays chrome-free, offers no exit, and cannot fly the camera");
	console.log("qa-preview-browser: all behavioral checks passed");
} finally {
	b.close();
}
