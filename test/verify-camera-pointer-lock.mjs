#!/usr/bin/env node
// Run the real FlyControls against a fake DOM and a hand-driven frame
// scheduler, to prove how viewport navigation takes and gives back pointer
// lock: Escape, stray releases, denied locks, touch and pen, late grants,
// unmount and a disabled state. qa-camera-pointer-lock-browser.mjs is the
// browser companion that proves the native lock and the React wiring.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import * as THREE from "three";
import { createWheelGlide, glideCamera } from "../src/scene-node/wheel-glide.js";

// Line 4 of controls.jsx holds three imports on one line; the whole line goes.
const source = readFileSync(new URL("../src/controls.jsx", import.meta.url), "utf8")
	.replace(/^import\b.*;[ \t]*$/gm, "")
	.replace(/^export /gm, "");

class FakeEvent {
	constructor(type, fields = {}) {
		Object.assign(this, fields);
		this.type = type;
	}
	preventDefault() { this.defaultPrevented = true; }
	stopPropagation() { this.stopped = true; }
}

// Listeners per type with a capture flag. Capture runs first, and a capture
// listener that stops propagation keeps the bubble listeners from running.
class FakeTarget {
	listeners = new Map();
	addEventListener(type, fn, options) {
		const capture = options === true || Boolean(options?.capture);
		this.listeners.set(type, [...(this.listeners.get(type) ?? []), { fn, capture }]);
	}
	removeEventListener(type, fn, options) {
		const capture = options === true || Boolean(options?.capture);
		this.listeners.set(type, (this.listeners.get(type) ?? []).filter((entry) => entry.fn !== fn || entry.capture !== capture));
	}
	dispatchEvent(event) {
		const all = [...(this.listeners.get(event.type) ?? [])];
		for (const { fn } of all.filter((entry) => entry.capture)) fn(event);
		if (!event.stopped) for (const { fn } of all.filter((entry) => !entry.capture)) fn(event);
		return event;
	}
}

const FRAME = 1 / 60;

function mount({ enabled = true, lockMode = "normal" } = {}) {
	const window = new FakeTarget();
	const document = new FakeTarget();
	const canvas = new FakeTarget();
	const captured = new Set();
	let lockRequests = 0;
	canvas.tagName = "CANVAS";
	canvas.style = {};
	canvas.focus = () => { document.activeElement = canvas; };
	canvas.setPointerCapture = (id) => { captured.add(id); };
	canvas.hasPointerCapture = (id) => captured.has(id);
	canvas.releasePointerCapture = (id) => { captured.delete(id); };
	// A real browser grants asynchronously; the test grants by hand.
	canvas.requestPointerLock = () => {
		lockRequests += 1;
		if (lockMode === "denied") throw new Error("Permission denied");
	};
	document.activeElement = null;
	document.pointerLockElement = null;
	document.exitPointerLock = () => {
		document.pointerLockElement = null;
		document.dispatchEvent(new FakeEvent("pointerlockchange"));
	};

	const effects = [];
	let frameCallback = () => {};
	let invalidations = 0;
	let nextRaf = 1;
	const rafQueue = new Map();
	const context = {
		THREE, window, document,
		CustomEvent: class { constructor(type, options = {}) { this.type = type; this.detail = options.detail; } },
		useRef: (current) => ({ current }),
		useState: (first) => [first()],
		createWheelGlide, glideCamera,
		useEffect: (effect) => { effects.push(effect); },
		useFrame: (callback) => { frameCallback = callback; },
		useThree: () => ({ gl: { domElement: canvas }, invalidate: () => { invalidations += 1; } }),
		requestAnimationFrame: (callback) => { const id = nextRaf++; rafQueue.set(id, callback); return id; },
		cancelAnimationFrame: (id) => { rafQueue.delete(id); },
		// Other tests cover the gesture friction and the nav announcements.
		noteCameraGesture: () => {},
		announceNav: () => {},
		stepFlySpeed: (value) => value,
	};
	const FlyControls = runInNewContext(`${source}\nFlyControls;`, context);

	const camera = new THREE.PerspectiveCamera();
	camera.position.set(1, 2, 4);
	const start = camera.position.clone();
	const state = { commits: 0, fly: undefined };
	FlyControls({
		enabled,
		camRef: { current: camera },
		look: { current: { yaw: 0, pitch: 0 } },
		onCameraChange: () => { state.commits += 1; },
		onFlyStateChange: (value) => { state.fly = value; },
	});
	const cleanups = effects.map((effect) => effect());

	const pointer = (type, fields = {}, target = canvas) => target.dispatchEvent(new FakeEvent(type, {
		pointerId: 1, pointerType: "mouse", button: 2, clientX: 100, clientY: 100, ...fields,
	}));
	return {
		window, document, canvas, camera, start, state, pointer,
		get lockRequests() { return lockRequests; },
		get invalidations() { return invalidations; },
		gesture: () => window.__cozyclayCameraGesture,
		grant() {
			document.pointerLockElement = canvas;
			document.dispatchEvent(new FakeEvent("pointerlockchange"));
		},
		frame(delta = FRAME) {
			const queued = [...rafQueue.values()];
			rafQueue.clear();
			queued.forEach((callback) => callback());
			frameCallback({}, delta);
		},
		key: (type, fields) => window.dispatchEvent(new FakeEvent(type, fields)),
		escape: () => window.dispatchEvent(new FakeEvent("keydown", { key: "Escape", code: "Escape" })),
		unmount: () => cleanups.forEach((cleanup) => cleanup?.()),
	};
}

// 1. Each navigation kind takes the lock for the hold and gives it back on release.
const KINDS = [
	{ kind: "fly", press: { button: 2 }, other: 0 },
	{ kind: "pan", press: { button: 1 }, other: 2 },
	{ kind: "orbit", press: { button: 0, altKey: true }, other: 2 },
];
for (const { kind, press, other } of KINDS) {
	const world = mount();
	world.pointer("pointerdown", press);
	assert.equal(world.lockRequests, 1, `${kind}: the press asks for pointer lock once`);
	world.pointer("lostpointercapture", press);
	assert.equal(world.gesture(), true, `${kind}: capture lost to a pending lock keeps the gesture`);
	world.grant();
	world.pointer("lostpointercapture", press);
	assert.equal(world.gesture(), true, `${kind}: capture lost to a held lock keeps the gesture`);
	const yawBefore = world.camera.rotation.y;
	world.pointer("pointermove", { ...press, movementX: 30, movementY: 10 });
	world.frame();
	assert.ok(world.invalidations > 0, `${kind}: the movement asks the demand renderer for a frame`);
	if (kind === "fly") {
		assert.ok(Math.abs(world.camera.rotation.y - yawBefore) > 0.01, `${kind}: locked movement turns the camera`);
	} else {
		assert.ok(world.camera.position.distanceTo(world.start) > 0.01, `${kind}: locked movement moves the camera`);
	}
	world.pointer("pointerup", { button: other });
	assert.equal(world.gesture(), true, `${kind}: releasing another button keeps the hold`);
	world.pointer("pointerup", { ...press, pointerId: 2 });
	assert.equal(world.gesture(), true, `${kind}: a release from another pointer keeps the hold`);
	world.pointer("pointerup", press);
	assert.equal(world.document.pointerLockElement, null, `${kind}: the release gives the lock back`);
	assert.equal(world.gesture(), false, `${kind}: the release ends the gesture`);
	assert.equal(world.state.commits, 2, `${kind}: one commit for the movement and one for the release`);
	assert.equal(world.escape().stopped, undefined, `${kind}: Escape after the release passes through`);
	world.unmount();
	console.log(`PASS ${kind}: the hold takes pointer lock, survives lost capture and stray releases, and gives it back on release`);
}

// 2. Escape during a locked fly ends the hold but keeps its default for the browser's unlock.
{
	const world = mount();
	let appEscapes = 0;
	world.window.addEventListener("keydown", (event) => { if (event.key === "Escape") appEscapes += 1; });
	world.pointer("pointerdown");
	world.grant();
	world.key("keydown", { key: "w", code: "KeyW" });
	world.frame();
	const escape = world.escape();
	assert.equal(escape.defaultPrevented, undefined, "Escape keeps its default so the browser can unlock");
	assert.equal(world.document.pointerLockElement, null, "Escape gives the lock back");
	assert.equal(appEscapes, 0, "the App never sees the Escape that ended the hold");
	assert.equal(world.state.fly, false, "the fly state ends with the hold");
	const held = world.camera.position.clone();
	world.frame();
	assert.ok(world.camera.position.equals(held), "the held keys were cleared with the hold");
	world.escape();
	assert.equal(appEscapes, 1, "the next Escape reaches the App");
	world.unmount();
	console.log("PASS Escape during a locked fly ends the hold, keeps the browser unlock and reaches the App only next time");
}

// 3. A browser unlock during a locked hold ends the hold.
{
	const world = mount();
	world.pointer("pointerdown");
	world.grant();
	world.document.exitPointerLock();
	assert.equal(world.gesture(), false, "a browser unlock ends the hold");
	assert.equal(world.escape().stopped, undefined, "the next Escape passes through");
	world.unmount();
	console.log("PASS a browser unlock during a hold ends the gesture");
}

// 4. A denied lock retries once, then falls back to client coordinates.
{
	const world = mount({ lockMode: "denied" });
	const yawBefore = world.camera.rotation.y;
	world.pointer("pointerdown");
	world.pointer("pointermove", { clientX: 150, clientY: 120 });
	world.pointer("pointermove", { clientX: 160, clientY: 125 });
	world.frame();
	assert.equal(world.lockRequests, 2, "a denied lock is retried once and then left alone for the hold");
	assert.ok(Math.abs(world.camera.rotation.y - yawBefore) > 0.01, "the camera still turns from client coordinates");
	world.pointer("pointerup", { pointerId: 1, button: 2 }, world.window);
	assert.equal(world.gesture(), false, "the window pointerup ends the unlocked hold");
	world.unmount();
	console.log("PASS a denied lock retries once and the hold falls back to client coordinates");
}

// 5. Touch and pen never ask for the lock.
for (const pointerType of ["touch", "pen"]) {
	const world = mount();
	world.pointer("pointerdown", { pointerType });
	world.pointer("pointermove", { pointerType, clientX: 140 });
	assert.equal(world.lockRequests, 0, `${pointerType}: no lock request`);
	world.unmount();
}

// 6. A late grant is handed straight back; unmount gives back a held lock.
{
	const world = mount();
	world.pointer("pointerdown");
	world.pointer("pointerup");
	world.grant();
	assert.equal(world.document.pointerLockElement, null, "a grant after the release is handed straight back");
	world.pointer("pointerdown");
	world.grant();
	world.unmount();
	assert.equal(world.document.pointerLockElement, null, "unmount during a hold gives the lock back");
	assert.equal(world.gesture(), false, "unmount during a hold clears the gesture");
}

// 7. Disabled controls never ask for the lock.
{
	const world = mount({ enabled: false });
	world.pointer("pointerdown");
	assert.equal(world.lockRequests, 0, "disabled controls make no lock request");
	world.unmount();
}

// 8. Unmount leaves alone a lock another camera tool owns.
{
	const world = mount();
	world.document.pointerLockElement = world.canvas;
	world.window.__cozyclayCameraGesture = true;
	world.unmount();
	assert.equal(world.document.pointerLockElement, world.canvas, "unmount keeps another tool's lock");
	assert.equal(world.gesture(), true, "unmount keeps another tool's gesture flag");
	world.document.exitPointerLock();
}
console.log("PASS touch and pen skip the lock, late grants go back, disabled controls ask nothing, and unmount releases only its own lock");

console.log("verify-camera-pointer-lock: all behavioral checks passed");
