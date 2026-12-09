#!/usr/bin/env node
// Execute the actual recording hook/frame callback under a deterministic
// effect and pointer-lock host. Native input is covered by the browser suite.
// The take ticks on the page's animation frame and shows its angle on the kernel's shot camera (bind/camera.js
// `shotShow`, held from the shot rigs by `shotHold`): this host keeps the frame callback and what was shown.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { activeAt, resolveRailSchedule } from "../src/camera-rail-schedule.js";
import { sampleAt } from "../src/sample-at.js";
import { aimRadiansPerPixel } from "../src/rail-aim-feel.js";
import { createCameraPerformance, createRailTake, framingFromCamera } from "../src/kernel/bind/camera.js";

// the walk recorder now lives in src/kernel/bind/camera.js, which reads the page's animation frame from this realm
globalThis.cancelAnimationFrame ??= () => {};
globalThis.requestAnimationFrame ??= () => 0;
const source = readFileSync(new URL("../src/use-rail-recording.jsx", import.meta.url), "utf8")
	.replace(/^import .*;\n/gm, "").replace(/^export /gm, "");
class Surface {
	listeners = new Map();
	addEventListener(type, fn) { this.listeners.set(type, [...(this.listeners.get(type) ?? []), fn]); }
	removeEventListener(type, fn) { this.listeners.set(type, (this.listeners.get(type) ?? []).filter(value => value !== fn)); }
	emit(type, args = {}) { for (const fn of this.listeners.get(type) ?? []) fn({ type, ...args }); }
}
// The Studio's look speed (0.0032 rad/px) with no smoothing: the raw recorder this test was written for.
const RAW_FEEL = { sensitivity: 0.0032 * 100 * 180 / Math.PI, smoothing: 0 };
function mount(feel = RAW_FEEL) {
	const document = new Surface(), window = new Surface(), effects = [], cleanup = [];
	const saved = [], errors = [], frameRef = { current: 22 }, look = { current: { yaw: 0, pitch: 0 } };
	let playing = false, active = false, requests = 0, tick, shown = null;
	const canvas = { requestPointerLock() { requests++; return undefined; } };
	document.pointerLockElement = null;
	document.exitPointerLock = () => { document.pointerLockElement = null; document.emit("pointerlockchange"); };
	const shot = { id: "rail", startFrame: 12, endFrame: 59, cameraKeys: [],
		camera: { mode: "rail", cameraRail: [{ x: -2, z: 4 }, { x: 2, z: 4 }], railFollow: { mode: "range", startFrame: 10, endFrame: 33 } } };
	const scene = { frameCount: 72, cameraTrack: Array.from({ length: 72 }, (_, frame) => ({
		pos: { x: frame / 20, y: 2, z: 4 }, yaw: 0.2, pitch: -0.1, fovDeg: 37, rollDeg: 17,
	})) };
	const context = { document, window, activeAt, resolveRailSchedule, sampleAt, aimRadiansPerPixel, createCameraPerformance, createRailTake, framingFromCamera, readRailAimFeel: () => feel,
		cancelAnimationFrame: () => {}, requestAnimationFrame: callback => { tick = callback; return 1; },
		shotShow: value => { shown = value; }, shotHold: () => null, shotLook: () => null, walkEye: () => null,
		ko: en => en,
		useRef: current => ({ current }), useCallback: callback => callback,
		useEffect: effect => effects.push(effect), useLayoutEffect: effect => effects.push(effect),
		useState: initial => [typeof initial === "function" ? initial() : initial, value => { active = value; }],
	};
	const { useCameraPerformance: Recording } = runInNewContext(`${source}\n({useCameraPerformance});`, context);
	const options = { shot, scene, frameRef, look, playing,
		stageRef: { current: { querySelector: () => canvas } }, manualRef: { current: false },
		previewEndRef: { current: null }, fps: 24, setFrame: value => { frameRef.current = value; },
		setPlaying: value => { playing = value; }, enterShotLook: () => {}, setMovePlaying: () => {},
		writeTake: (id, take) => saved.push({ id, take }), writeKeys: () => { throw Error("rail cannot write keys"); },
		notify: () => {}, onLockError: () => errors.push("lock"),
	};
	const controller = Recording(options);
	for (const effect of effects) cleanup.push(effect());
	return { controller, options, document, window, look, saved, errors, get shown() { return shown; },
		grant: () => { document.pointerLockElement = canvas; document.emit("pointerlockchange"); },
		frame: frame => { frameRef.current = frame; tick(); },
		move: (movementX, movementY) => document.emit("mousemove", { movementX, movementY }),
		get state() { return { active, playing, requests }; },
		cleanup: () => cleanup.reverse().forEach(fn => fn?.()),
	};
}
{
	const h = mount();
	assert.equal(h.controller.start(), true);
	assert.equal(h.state.requests, 1, "record requests mouse capture once");
	h.grant();
	assert.equal(h.state.playing, true, "capture starts real playback");
	assert.equal(h.window.__cozyclayCameraGesture, true, "mouse aim shares the existing transient camera-render path");
	h.frame(22);
	h.move(30, -10); h.frame(34);
	assert.ok(Math.abs(h.shown.yaw - (0.2 - 30 * 0.0032)) < 1e-9);
	assert.ok(Math.abs(h.shown.position[0] - 34 / 20) < 1e-9, "mouse cannot move the rail position");
	assert.equal(h.shown.fov, 37);
	assert.ok(Math.abs(h.shown.roll - 17 * Math.PI / 180) < 1e-9);
	h.move(-10, 4); h.frame(45);
	assert.equal(h.state.playing, false);
	assert.equal(h.document.pointerLockElement, null, "completed take releases mouse");
	assert.equal(h.window.__cozyclayCameraGesture, false, "completed take restores the full-quality settled render");
	assert.equal(h.saved.length, 1, "one complete write at the actual final frame");
	const take = h.saved[0].take;
	assert.equal(take.startFrame, 10); assert.equal(take.samples.length, 24);
	assert.equal(take.samples[0].yaw, 0.2);
	assert.ok(Math.abs(take.samples[12].yaw - 0.104) < 1e-9);
	assert.ok(Math.abs(take.samples[23].yaw - 0.136) < 1e-9);
	// frames 23 to 33 were never rendered: they lie on the line from the frame-22 angle to the frame-34 one (#1455)
	for (let i = 1; i < 12; i += 1) assert.ok(Math.abs(take.samples[i].yaw - (0.2 + (0.104 - 0.2) * i / 12)) < 1e-9, `skipped display frame ${i} lies between its shown neighbours`);
	assert.ok(take.samples.slice(1, 13).every((sample, i) => sample.yaw < take.samples[i].yaw), "the pan keeps going through them: no frame repeats the one before");
	h.cleanup();
}
for (const interruption of ["escape", "blur", "unlock", "error"]) {
	const h = mount();
	h.controller.start(); h.grant(); h.frame(22); h.move(20, 10);
	if (interruption === "escape") h.window.emit("keydown", { key: "Escape", stopPropagation() {} });
	if (interruption === "blur") h.window.emit("blur");
	if (interruption === "unlock") h.document.exitPointerLock();
	if (interruption === "error") h.document.emit("pointerlockerror");
	assert.equal(h.saved.length, 0, `${interruption} leaves the previous take untouched`);
	assert.equal(h.state.playing, false, `${interruption} stops the rail`);
	assert.equal(h.document.pointerLockElement, null, `${interruption} releases mouse capture`);
	assert.equal(h.window.__cozyclayCameraGesture, false, `${interruption} restores the settled renderer`);
	h.cleanup();
}
{
	const h = mount();
	let grant;
	const request = new Promise(resolve => { grant = resolve; });
	h.options.stageRef.current.querySelector().requestPointerLock = () => request;
	h.controller.start(); h.controller.rail.cancel();
	h.grant(); grant(); await request;
	assert.equal(h.document.pointerLockElement, null, "a late grant after cancellation releases capture");
	assert.equal(h.saved.length, 0);
	h.cleanup();
}
{
	const h = mount();
	let deny;
	const request = new Promise((_, reject) => { deny = reject; });
	const canvas = h.options.stageRef.current.querySelector();
	canvas.requestPointerLock = () => request;
	h.controller.start(); h.controller.rail.cancel();
	canvas.requestPointerLock = () => undefined;
	h.controller.start(); h.grant();
	deny(new Error("old request denied")); await request.catch(() => {});
	assert.equal(h.state.playing, true, "a stale rejection cannot cancel the next recording");
	assert.equal(h.errors.length, 0, "a stale rejection is not a current permission error");
	h.controller.rail.cancel(); h.cleanup();
}
{
	// The user's feel: 7 degrees per 100 px through a 0.2 s filter on the production clock. The camera
	// shows the filtered angle and the take keeps exactly that, frame by frame.
	const h = mount({ sensitivity: 7, smoothing: 0.2 }), turn = 100 * 0.07 * Math.PI / 180;
	h.controller.start(); h.grant(); h.frame(22);
	h.move(100, 0); h.frame(22);
	assert.equal(h.shown.yaw, 0.2, "no production time has passed: the filter has not moved yet");
	const seen = [];
	for (let frame = 23; frame <= 45; frame += 1) { h.frame(frame); seen.push(h.shown.yaw); }
	const weight = 1 - Math.exp(-1 / 24 / 0.2);
	assert.ok(Math.abs(seen[0] - (0.2 - turn * weight)) < 1e-9, `one frame in: ${seen[0]}`);
	const settled = 0.2 - turn * (1 - Math.exp(-23 / 24 / 0.2));
	assert.ok(Math.abs(seen.at(-1) - settled) < 1e-9, "the turn eases in with the filter's time constant");
	const take = h.saved[0].take;
	assert.deepEqual(Array.from(take.samples.slice(1), sample => sample.yaw), seen, "the take is what the camera showed");
	assert.deepEqual([take.samples[0].yaw, take.samples[0].pitch], [0.2, -0.1], "the take starts on the shot's own angle at its first frame: no jump into it");
	for (let i = 2; i < take.samples.length; i += 1) assert.ok(take.samples[i].yaw <= take.samples[i - 1].yaw, "a flick becomes one steady pan, no overshoot");
	h.cleanup();
}
{
	// Smoothing 0 at any sensitivity is the raw mouse: every sample is the movement so far times the sensitivity.
	const h = mount({ sensitivity: 7, smoothing: 0 }), perPixel = 0.07 * Math.PI / 180;
	h.controller.start(); h.grant(); h.frame(22);
	let moved = 0;
	for (let frame = 23; frame <= 45; frame += 1) {
		const dx = (frame % 5) * 7 - 11; moved += dx;
		h.move(dx, 0); h.frame(frame);
		assert.ok(Math.abs(h.shown.yaw - (0.2 - moved * perPixel)) < 1e-12, `raw at frame ${frame}`);
	}
	const samples = h.saved[0].take.samples;
	assert.equal(samples[0].yaw, 0.2);
	assert.ok(Math.abs(samples.at(-1).yaw - (0.2 - moved * perPixel)) < 1e-12, "and the take keeps it");
	h.cleanup();
}
{
	// Display frames skipped while smoothing: the filter steps by the production time that passed, and the
	// frames nobody saw lie on the line between the angles shown on either side (they are not filtered again).
	const h = mount({ sensitivity: 7, smoothing: 0.2 }), turn = 100 * 0.07 * Math.PI / 180;
	h.controller.start(); h.grant(); h.frame(22);
	h.move(100, 0); h.frame(34);
	const shown = h.shown.yaw;
	assert.ok(Math.abs(shown - (0.2 - turn * (1 - Math.exp(-12 / 24 / 0.2)))) < 1e-12, "twelve frames of production time in one step");
	h.frame(45);
	const samples = h.saved[0].take.samples;
	assert.equal(samples.length, 24, "one sample per frame of the range, no gaps");
	assert.ok(Math.abs(samples[11].yaw - (0.2 + (shown - 0.2) * 11 / 12)) < 1e-12, "a skipped frame lies between what was shown before and after it");
	assert.equal(samples[12].yaw, shown, "the observed frame keeps what the camera showed then");
	h.cleanup();
}
console.log("PASS actual rail recorder lifecycle: aim input, full range, skipped display frames, authored optics, auto-stop and interruption discard, the user's sensitivity and smoothing (0 is the raw mouse), the first sample on the shot's angle");
