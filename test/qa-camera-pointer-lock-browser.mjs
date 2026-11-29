#!/usr/bin/env node
// Browser acceptance for viewport pointer lock: real Chromium lock and the
// React wiring. Event orders, denial, late grants and stray releases are
// covered without a browser by verify-camera-pointer-lock.mjs.
import assert from "node:assert/strict";
import { assertPose, cameraBrowser } from "./camera-browser-harness.mjs";

const CANVAS = ".stage canvas";
const LOCKED = `document.pointerLockElement === document.querySelector(${JSON.stringify(CANVAS)})`;
const UNLOCKED = "document.pointerLockElement === null";

const b = await cameraBrowser();
try {
	await b.seed();

	// Free camera: a right-drag takes the lock, turns the view and lets go without touching the shot.
	const shotBefore = await b.pose("shotCam");
	const yawBefore = (await b.pose("editorCam")).yaw;
	const { x, y } = await b.centre(CANVAS);
	await b.mouse("mouseMoved", { x, y });
	await b.change(LOCKED, () => b.mouse("mousePressed", { x, y, button: "right", buttons: 2, clickCount: 1 }));
	assert.equal(await b.evaluate(LOCKED), true, "a right press gives the canvas pointer lock");
	await b.change(`Math.abs(window.__cozyclay.editorCam.rotation.y - ${yawBefore}) > 0.01`,
		() => b.mouse("mouseMoved", { x: x + 90, y: y + 24, button: "right", buttons: 2 }));
	assert.ok(Math.abs((await b.pose("editorCam")).yaw - yawBefore) > 0.01, "the right-held move turns the editor camera");
	await b.change(UNLOCKED, () => b.mouse("mouseReleased", { x: x + 90, y: y + 24, button: "right", buttons: 0, clickCount: 1 }));
	assert.equal(await b.evaluate(UNLOCKED), true, "the right release gives the lock back");
	assertPose(await b.pose("shotCam"), shotBefore, "the free-camera drag leaves the shot camera alone");
	assert.equal(await b.evaluate("window.__cozyclayCameraGesture"), false, "the gesture ends with the release");
	await b.escape();
	assert.equal(await b.evaluate("window.__cozyclay.lookThroughShot"), false, "Escape after the drag does not enter shot-look");
	console.log("PASS free-camera right-drag takes real pointer lock, turns the view and lets go without changing the shot");

	// Shot-look: the inset button is hidden in the Studio, so the dock card's look button is the way in.
	await b.change("window.__cozyclay?.lookThroughShot === true", () => b.click(".dock-shot-card .dock-shot-look"));
	assert.equal(await b.evaluate("window.__cozyclay.lookThroughShot"), true, "the dock look button enters shot-look");
	const centre = await b.centre(CANVAS);
	await b.mouse("mouseMoved", centre);
	await b.change(LOCKED, () => b.mouse("mousePressed", { ...centre, button: "right", buttons: 2, clickCount: 1 }));
	assert.equal(await b.evaluate(LOCKED), true, "a right press in shot-look gives the canvas pointer lock");
	await b.change(`${UNLOCKED} && window.__cozyclayCameraGesture === false`, () => b.escape());
	assert.equal(await b.evaluate(UNLOCKED), true, "Escape gives the lock back");
	assert.equal(await b.evaluate("window.__cozyclayCameraGesture"), false, "Escape ends the gesture");
	// Chromium may spend the first Escape on its own unlock; then the very next one must leave shot-look.
	if (await b.evaluate("window.__cozyclay.lookThroughShot")) {
		await b.change("window.__cozyclay.lookThroughShot === false", () => b.escape());
	}
	assert.equal(await b.evaluate("window.__cozyclay.lookThroughShot"), false, "the next Escape leaves shot-look");
	assert.equal(await b.evaluate("window.__cozyclay.activeCam === window.__cozyclay.editorCam"), true, "the editor camera is active again");
	assert.equal(await b.evaluate("globalThis.playMode"), false, "leaving shot-look never opens the player");
	await b.mouse("mouseReleased", { ...centre, button: "right", buttons: 0, clickCount: 1 });
	console.log("PASS native Escape gives back pointer lock and the next Escape leaves shot-look when Chromium unlocks first");

	console.log("qa-camera-pointer-lock-browser: all behavioral checks passed");
} finally {
	b.close();
}
