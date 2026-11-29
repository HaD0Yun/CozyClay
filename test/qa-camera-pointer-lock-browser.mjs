#!/usr/bin/env node
// Native Chromium pointer-lock acceptance for viewport navigation. The Node
// companion (verify-camera-pointer-lock.mjs) covers orderings, denial, late grants and stray pointerups.
import assert from "node:assert/strict";
import { cameraBrowser, assertPose } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
try {
	await b.seed();
	const shot = await b.pose();
	const editor = await b.pose("editorCam");
	const p = await b.centre(".stage canvas");
	await b.mouse("mouseMoved", { x: p.x, y: p.y });
	await b.change("document.pointerLockElement === document.querySelector('.stage canvas')", () =>
		b.mouse("mousePressed", { x: p.x, y: p.y, button: "right", buttons: 2, clickCount: 1 }));
	await b.change(`Math.abs(window.__cozyclay.editorCam.rotation.y - ${editor.yaw}) > 0.01`, () =>
		b.mouse("mouseMoved", { x: p.x + 90, y: p.y + 24, button: "right", buttons: 2 }));
	await b.change("document.pointerLockElement === null", () =>
		b.mouse("mouseReleased", { x: p.x + 90, y: p.y + 24, button: "right", buttons: 0, clickCount: 1 }));
	assertPose(await b.pose(), shot, "flying the free camera leaves the recording camera");
	assert.equal(await b.evaluate("window.__cozyclayCameraGesture"), false, "the release ends the navigation gesture");
	await b.escape();
	assert.equal(await b.evaluate("window.__cozyclay.lookThroughShot"), false, "Escape after a free fly stays in the free camera");
	console.log("PASS free-camera right-drag acquires real pointer lock, turns the view and releases without changing the shot");

	// Studio enters shot-look from the dock Shot Camera card (#570 hides the inset button).
	await b.change("window.__cozyclay.lookThroughShot === true", () => b.click(".dock-shot-card .dock-shot-look"));
	const shotPoint = await b.centre(".stage canvas");
	await b.mouse("mouseMoved", { x: shotPoint.x, y: shotPoint.y });
	await b.change("document.pointerLockElement === document.querySelector('.stage canvas')", () =>
		b.mouse("mousePressed", { x: shotPoint.x, y: shotPoint.y, button: "right", buttons: 2, clickCount: 1 }));
	await b.change("document.pointerLockElement === null", () => b.escape());
	assert.equal(await b.evaluate("window.__cozyclayCameraGesture"), false, "Escape ends the shot-camera hold");
	// Chromium may consume the first Esc as its own unlock gesture; then the very
	// next Esc must leave shot-look, with no waiting in between.
	if (await b.evaluate("window.__cozyclay.lookThroughShot")) {
		await b.change("window.__cozyclay.lookThroughShot === false", () => b.escape());
	}
	assert.equal(await b.evaluate("window.__cozyclay.activeCam === window.__cozyclay.editorCam"), true, "Escape returns to the free camera");
	assert.equal(await b.evaluate("globalThis.playMode"), false, "leaving shot-look never opens the player");
	await b.mouse("mouseReleased", { x: shotPoint.x, y: shotPoint.y, button: "right", buttons: 0, clickCount: 1 });
	console.log("PASS native Escape releases pointer lock; the immediate next Escape leaves shot-look if Chromium unlocks first");
	console.log("qa-camera-pointer-lock-browser: all behavioral checks passed");
} finally {
	b.close();
}
