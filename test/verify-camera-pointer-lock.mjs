#!/usr/bin/env node
// Runs the real FlyControls handlers of src/controls.jsx against a deterministic
// fake DOM and scheduler: no browser, no timers. The browser QA
// (qa-camera-pointer-lock-browser.mjs) proves native lock and the React wiring.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import * as THREE from "three";

const source = readFileSync(new URL("../src/controls.jsx", import.meta.url), "utf8")
	.replace(/^import .*;\n/gm, "")
	.replace(/^export /gm, "");

/** A plain event target with a capture phase: capture listeners run first, and
 * a stopPropagation() there skips the bubble listeners. */
class Target {
	listeners = new Map();
	addEventListener(type, fn, capture) {
		this.listeners.set(type, [...(this.listeners.get(type) ?? []), { fn, capture: capture === true }]);
	}
	removeEventListener(type, fn) {
		this.listeners.set(type, (this.listeners.get(type) ?? []).filter((entry) => entry.fn !== fn));
	}
	dispatchEvent(event) {
		event.preventDefault ??= () => { event.defaultPrevented = true; };
		event.stopPropagation ??= () => { event.stopped = true; };
		const entries = [...(this.listeners.get(event.type) ?? [])];
		for (const entry of entries) if (entry.capture) entry.fn(event);
		if (event.stopped) return event;
		for (const entry of entries) if (!entry.capture) entry.fn(event);
		return event;
	}
}

function mount({ lock = "granted", enabled = true } = {}) {
	const window = new Target(), document = new Target(), canvas = new Target();
	const frames = new Map();
	let nextFrame = 0;
	const effects = [];
	let frameCallback = null;
	let requests = 0, commits = 0, invalidations = 0;
	let fly = false;
	const captured = new Set();
	canvas.style = {};
	canvas.focus = () => { document.activeElement = canvas; };
	canvas.setPointerCapture = (id) => { captured.add(id); };
	canvas.hasPointerCapture = (id) => captured.has(id);
	canvas.releasePointerCapture = (id) => { captured.delete(id); };
	canvas.requestPointerLock = () => {
		requests += 1;
		if (lock === "denied") throw new Error("Permission denied");
	};
	document.pointerLockElement = null;
	document.exitPointerLock = () => {
		document.pointerLockElement = null;
		document.dispatchEvent({ type: "pointerlockchange" });
	};
	const context = {
		THREE, window, document,
		CustomEvent: class { constructor(type, options) { this.type = type; this.detail = options?.detail; } },
		useRef: (current) => ({ current }),
		useEffect: (effect) => effects.push(effect),
		useFrame: (callback) => { frameCallback = callback; },
		useThree: () => ({ gl: { domElement: canvas }, invalidate: () => { invalidations += 1; } }),
		requestAnimationFrame: (fn) => { nextFrame += 1; frames.set(nextFrame, fn); return nextFrame; },
		cancelAnimationFrame: (id) => { frames.delete(id); },
		// controls.jsx's camera:thrash hook (thrash-friction.js); its detector has its own tests.
		noteCameraGesture: () => {},
		// the camera tutorial's cozyclay:nav signal (nav-signal.js); verify-guest-start covers it.
		announceNav: () => {},
	};
	const FlyControls = runInNewContext(`${source}\nFlyControls;`, context);
	const camera = new THREE.PerspectiveCamera();
	camera.position.set(1, 2, 4);
	const look = { current: { yaw: 0, pitch: 0 } };
	FlyControls({
		enabled,
		camRef: { current: camera },
		look,
		onCameraChange: () => { commits += 1; },
		onFlyStateChange: (value) => { fly = value; },
	});
	const cleanups = effects.map((effect) => effect());
	const pointer = (type, props = {}) => canvas.dispatchEvent({
		type, pointerId: 1, pointerType: "mouse", button: 2, clientX: 100, clientY: 100, ...props,
	});
	const escape = () => window.dispatchEvent({ type: "keydown", key: "Escape", code: "Escape" });
	const grant = () => {
		document.pointerLockElement = canvas;
		document.dispatchEvent({ type: "pointerlockchange" });
	};
	return {
		window, document, canvas, camera, look, pointer, escape, grant,
		frame: (delta = 1 / 60) => frameCallback?.({}, delta),
		flush: () => {
			const pending = [...frames.values()];
			frames.clear();
			pending.forEach((fn) => fn());
		},
		cleanup: () => cleanups.forEach((fn) => fn?.()),
		get state() {
			return { requests, commits, invalidations, fly, gesture: window.__cozyclayCameraGesture };
		},
	};
}

for (const [kind, button, altKey] of [["fly", 2, false], ["pan", 1, false], ["orbit", 0, true]]) {
	const h = mount();
	const start = h.camera.position.clone();
	h.pointer("pointerdown", { button, altKey });
	assert.equal(h.state.requests, 1, `${kind}: the press asks for pointer lock once`);
	h.pointer("lostpointercapture", { button });
	assert.equal(h.state.gesture, true, `${kind}: capture lost to a pending lock keeps the hold`);
	h.grant();
	h.pointer("lostpointercapture", { button });
	h.pointer("pointermove", { button, clientX: 100, clientY: 100, movementX: 30, movementY: 10 });
	h.frame();
	if (kind === "fly") assert.ok(Math.abs(h.camera.rotation.y) > 0.01, "fly: locked movement turns the view");
	else assert.ok(h.camera.position.distanceTo(start) > 0.01, `${kind}: locked movement moves the camera`);
	h.pointer("pointerup", { button: (button + 1) % 3 });
	assert.equal(h.state.gesture, true, `${kind}: another button's release does not end the hold`);
	h.pointer("pointerup", { pointerId: 2, button });
	assert.equal(h.state.gesture, true, `${kind}: another pointer's release does not end the hold`);
	h.pointer("pointerup", { button });
	assert.equal(h.document.pointerLockElement, null, `${kind}: the release exits pointer lock`);
	assert.equal(h.state.gesture, false, `${kind}: the release ends the gesture`);
	assert.equal(h.state.commits, 2, `${kind}: one commit for the move, one for the release`);
	assert.equal(h.escape().stopped, undefined, `${kind}: an Escape after the release passes through`);
	h.cleanup();
	console.log(`PASS ${kind}: native-lock event sequence, movement, stray releases, commit and immediate Escape`);
}

{
	const h = mount();
	let appEscapes = 0;
	h.window.addEventListener("keydown", (e) => { if (e.key === "Escape") appEscapes += 1; });
	h.pointer("pointerdown");
	h.grant();
	h.window.dispatchEvent({ type: "keydown", key: "w", code: "KeyW" });
	h.frame();
	const escape = h.escape();
	assert.equal(escape.defaultPrevented, undefined, "Escape keeps its default so the browser unlocks");
	assert.equal(h.document.pointerLockElement, null, "Escape releases the lock");
	assert.equal(appEscapes, 0, "the App's Escape does not see the one that ended the hold");
	assert.equal(h.state.fly, false, "Escape ends the fly state");
	const held = h.camera.position.clone();
	h.frame();
	assert.ok(h.camera.position.equals(held), "held keys are cleared by Escape");
	h.escape();
	assert.equal(appEscapes, 1, "the next Escape reaches the App");
	h.cleanup();
	console.log("PASS Escape during a held fly ends the hold, keeps the unlock default and clears keys");
}

{
	const h = mount();
	h.pointer("pointerdown");
	h.grant();
	h.document.exitPointerLock();
	assert.equal(h.state.gesture, false, "a browser unlock ends the hold");
	assert.equal(h.escape().stopped, undefined, "the Escape after an unlock passes through");
	h.cleanup();
	console.log("PASS an unlock before the keydown ends the hold and frees the next Escape");
}

{
	const h = mount({ lock: "denied" });
	h.pointer("pointerdown");
	h.pointer("pointermove", { clientX: 150, clientY: 120 });
	h.pointer("pointermove", { clientX: 160, clientY: 125 });
	h.frame();
	assert.equal(h.state.requests, 2, "a denied lock is retried once, then never again in the hold");
	assert.ok(Math.abs(h.camera.rotation.y) > 0.01, "client coordinates still fly without the lock");
	h.window.dispatchEvent({ type: "pointerup", pointerId: 1, button: 2 });
	assert.equal(h.state.gesture, false, "the window pointerup ends an unlocked hold");
	h.cleanup();
	console.log("PASS denied lock falls back to client coordinates and the window release");
}

for (const pointerType of ["touch", "pen"]) {
	const h = mount();
	h.pointer("pointerdown", { pointerType });
	h.pointer("pointermove", { pointerType, clientX: 140 });
	assert.equal(h.state.requests, 0, `${pointerType}: no pointer lock is requested`);
	h.cleanup();
}

{
	const h = mount();
	h.pointer("pointerdown");
	h.pointer("pointerup");
	h.grant();
	assert.equal(h.document.pointerLockElement, null, "a grant after the release is handed back at once");
	h.pointer("pointerdown");
	h.grant();
	h.cleanup();
	assert.equal(h.document.pointerLockElement, null, "unmount releases a navigation lock");
	assert.equal(h.state.gesture, false, "unmount clears the gesture flag");
}

{
	const h = mount({ enabled: false });
	h.pointer("pointerdown");
	assert.equal(h.state.requests, 0, "disabled controls never ask for the lock");
	h.cleanup();
}

{
	const h = mount();
	// Another camera tool may own the same canvas lock without a navigation
	// hold. Disabling fly controls must not unlock that recording.
	h.document.pointerLockElement = h.canvas;
	h.window.__cozyclayCameraGesture = true;
	h.cleanup();
	assert.equal(h.document.pointerLockElement, h.canvas, "cleanup only releases a navigation-owned lock");
	assert.equal(h.window.__cozyclayCameraGesture, true, "cleanup preserves another camera tool's render ownership");
	h.document.exitPointerLock();
}
console.log("PASS touch/pen fallback, late grant, cleanup and disabled player controls");
console.log("verify-camera-pointer-lock: all behavioral checks passed");
