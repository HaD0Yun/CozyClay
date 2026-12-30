#!/usr/bin/env node
import assert from "node:assert/strict";
import * as THREE from "three";
import { livePreview } from "../src/scene-node/live-preview.js";
import { createRuntimeErrors } from "../src/scene-node/source-error.js";
import { setPlaybackFrame } from "../src/motion/playback-frame-store.js";

// Prove that livePreview waits boundedly for React's <SceneCameras> / <CaptureRig>
// refs instead of failing immediately with "Shot camera is not ready.", cancels
// promptly when a newer revision arrives, and still times out cleanly when the
// camera never mounts.
let activeSource = null;
const replies = new Map();
const waiters = new Map();

globalThis.EventSource = class MockEventSource {
	constructor(url) {
		this.url = url;
		this.closed = false;
		activeSource = this;
	}
	close() { this.closed = true; }
};

globalThis.window = {
	addEventListener() {},
};

globalThis.document = {
	createElement(tag) {
		assert.equal(tag, "canvas");
		return {
			width: 0,
			height: 0,
			getContext(kind) {
				assert.equal(kind, "2d");
				return {
					createImageData(width, height) {
						return { data: new Uint8ClampedArray(width * height * 4), width, height };
					},
					putImageData() {},
				};
			},
			toDataURL(mime) {
				assert.equal(mime, "image/jpeg");
				return "data:image/jpeg;base64,ZmFrZS1qcGVn";
			},
		};
	},
};

globalThis.fetch = async (url, init) => {
	assert.equal(url, "./reply");
	const { id, result } = JSON.parse(init.body);
	replies.set(id, result);
	const resolve = waiters.get(id);
	if (resolve) {
		waiters.delete(id);
		resolve(result);
	}
	return { text: async () => "ok" };
};

function waitForReply(id) {
	if (replies.has(id)) return Promise.resolve(replies.get(id));
	return new Promise(resolve => { waiters.set(id, resolve); });
}

function sendMessage(payload) {
	activeSource.onmessage({ data: JSON.stringify(payload) });
}

function makeView({ readyAfterTicks = 0, mountAfterTicks = 0, useReadyFlag = true } = {}) {
	let readyChecks = 0;
	let mountChecks = 0;
	let openCalls = 0;
	let disposeCalls = 0;
	const scene = new THREE.Scene();
	const cube = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1));
	cube.name = "Cube";
	scene.add(cube);
	const camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 100);
	camera.position.set(0, 1, 5);
	camera.lookAt(0, 0, 0);
	scene.updateMatrixWorld(true);
	camera.updateMatrixWorld(true);

	const shots = [{ name: "Shot 1", startFrame: 0, endFrame: 119, cameraKeys: [], camera: {} }];
	const source = {
		detached: false,
		template: { scenes: [{ shotDocument: { shots } }] },
		identities: { roots: [{ name: "Cube", id: "three-Cube" }] },
		instances: { rootFor: id => (id === "three-Cube" ? cube : null) },
		get mounted() {
			mountChecks += 1;
			return mountChecks > mountAfterTicks;
		},
	};

	const shotPreview = {
		aspect: 16 / 9,
		...(useReadyFlag ? {
			ready() {
				readyChecks += 1;
				return readyChecks > readyAfterTicks;
			},
		} : {}),
		open(size) {
			openCalls += 1;
			if (!useReadyFlag && openCalls <= readyAfterTicks) return null;
			return {
				render({ measureOnly, inspect, later }) {
					if (inspect) inspect(scene, camera);
					if (measureOnly) return null;
					const pixels = new Uint8Array(size.width * size.height * 4);
					return later ? () => pixels : pixels;
				},
				dispose() { disposeCalls += 1; },
			};
		},
		sampleFrames(frames, _target, draw) {
			for (let i = 0; i < frames.length; i += 1) draw(frames[i], i);
		},
	};

	return {
		stats: () => ({ readyChecks, mountChecks, openCalls, disposeCalls }),
		editor: {
			notify() {},
			view: {
				source,
				projectName: "Demo",
				activeSceneId: "source-demo",
				tlFrameCount: 120,
				tlFps: 24,
				selectedHierarchyId: null,
				sceneObjects: [{ id: "three-Cube", name: "Cube", hidden: false, x: 0, y: 0, z: 0, rotX: 0, rot: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1 }],
				characters: [],
				pencil: [],
				shots,
				recState: "idle",
				shotPreview,
			},
		},
	};
}

let currentEditor = null;
livePreview("rev-0", "", async () => {}, () => currentEditor);

// 1. scene_write / status with frames waits when source.mounted is true but
// shotPreview.ready() is false for several ticks, without leaking targets.
{
	const harness = makeView({ readyAfterTicks: 3, mountAfterTicks: 0, useReadyFlag: true });
	currentEditor = harness.editor;
	sendMessage({ id: "req-1", action: "status", revision: "rev-1", frames: [0, 24] });
	const result = await waitForReply("req-1");
	assert.equal(result.revision, "rev-1");
	assert.equal(result.captureError, undefined, "delayed shot camera must not produce captureError");
	assert.equal(result.image, "ZmFrZS1qcGVn");
	assert.deepEqual(result.sheet.frames, [0, 24]);
	const stats = harness.stats();
	assert.ok(stats.readyChecks >= 4, "waited across multiple readiness checks");
	assert.equal(stats.openCalls, 1, "ready() avoided allocating targets while camera was unready");
	assert.equal(stats.disposeCalls, 1, "opened target was disposed cleanly");
}

// 2. action === "capture" waits when source.mounted flips true after initial ticks.
{
	const harness = makeView({ readyAfterTicks: 1, mountAfterTicks: 2, useReadyFlag: true });
	currentEditor = harness.editor;
	sendMessage({ id: "req-2", action: "capture", revision: "rev-2", frame: 12 });
	const result = await waitForReply("req-2");
	assert.equal(result.revision, "rev-2");
	assert.equal(result.error, undefined);
	assert.equal(result.frame, 12);
	assert.equal(result.image, "ZmFrZS1qcGVn");
	assert.equal(harness.stats().disposeCalls, 1);
}

// 3. action === "measure" also waits when shotPreview has no ready() helper and
// open() returns null until refs attach.
{
	const harness = makeView({ readyAfterTicks: 2, mountAfterTicks: 0, useReadyFlag: false });
	currentEditor = harness.editor;
	sendMessage({ id: "req-3", action: "measure", revision: "rev-3", frames: [0], inspect: ["Cube"] });
	const result = await waitForReply("req-3");
	assert.equal(result.revision, "rev-3");
	assert.equal(result.error, undefined);
	assert.equal(result.measurements.length, 1);
	assert.equal(result.measurements[0].frame, 0);
	assert.equal(harness.stats().openCalls, 3);
	assert.equal(harness.stats().disposeCalls, 1);
}

// 4. A newer revision cancels an in-flight readiness wait promptly.
{
	const harness = makeView({ readyAfterTicks: 1000, mountAfterTicks: 0, useReadyFlag: true });
	currentEditor = harness.editor;
	const started = Date.now();
	sendMessage({ id: "req-4", action: "status", revision: "rev-4", frames: [0] });
	setTimeout(() => sendMessage({ revision: "rev-5" }), 80);
	const result = await waitForReply("req-4");
	const elapsed = Date.now() - started;
	assert.equal(result.revision, "rev-4");
	assert.match(result.error, /Scene changed while sampling/);
	assert.ok(elapsed < 1000, `revision preemption canceled promptly (${elapsed}ms)`);
}

// 5. Bounded timeout reports "Shot camera is not ready." cleanly when refs never mount.
{
	const harness = makeView({ readyAfterTicks: 1000, mountAfterTicks: 0, useReadyFlag: true });
	currentEditor = harness.editor;
	const started = Date.now();
	sendMessage({ id: "req-5", action: "status", revision: "rev-6", frames: [0] });
	const result = await waitForReply("req-5");
	const elapsed = Date.now() - started;
	assert.equal(result.revision, "rev-6");
	assert.equal(result.rejected, undefined, "timeout must not reject valid scene code");
	assert.equal(result.captureError, "Shot camera is not ready.");
	assert.ok(elapsed >= 1900 && elapsed < 3500, `bounded timeout elapsed cleanly (${elapsed}ms)`);
	assert.equal(harness.stats().openCalls, 0);
}

// 6. authored-scenes-3: runtime frame()/cameraFrame() errors are caught, reported once with line info,
// exposed on scene_status, and cleared when a fixed revision replaces the source.
{
	const rev = "rev-runtime";
	const runtimeErrors = createRuntimeErrors(rev);
	let notifications = 0, seekCalls = 0;
	const unsub = runtimeErrors.subscribe(() => { notifications += 1; });
	const fakeSource = {
		seek(frame) {
			seekCalls += 1;
			if (frame > 100) {
				const err = new Error("late boom");
				err.stack = `Error: late boom\n    at Object.frame (http://127.0.0.1:5196/scene/content.js?revision=${rev}:8:44)`;
				throw err;
			}
		},
	};
	assert.equal(runtimeErrors.seek(fakeSource, 10), true);
	assert.equal(runtimeErrors.current(), null);
	assert.equal(runtimeErrors.seek(fakeSource, 195), false);
	assert.equal(notifications, 1);
	assert.equal(runtimeErrors.current().error, "late boom");
	assert.deepEqual(runtimeErrors.current().sourceAt, [8, 44]);
	assert.equal(runtimeErrors.current().text, "late boom (Scene 8:44)");
	// Repeated ticks on the same failing frame skip re-execution completely.
	const callsBeforeRepeat = seekCalls;
	assert.equal(runtimeErrors.seek(fakeSource, 195), false);
	assert.equal(runtimeErrors.seek(fakeSource, 195), false);
	assert.equal(seekCalls, callsBeforeRepeat);
	// Playback through further failing frames does not re-notify the same error.
	assert.equal(runtimeErrors.seek(fakeSource, 196), false);
	assert.equal(notifications, 1);
	// On the failing frame, scene_status exposes the runtime error with source location.
	const harness = makeView({ readyAfterTicks: 0, mountAfterTicks: 0, useReadyFlag: true });
	harness.editor.view.source.runtimeErrors = runtimeErrors;
	currentEditor = harness.editor;
	setPlaybackFrame(196);
	sendMessage({ id: "req-6", action: "status", revision: rev });
	const badStatus = await waitForReply("req-6");
	assert.equal(badStatus.error, "late boom");
	assert.deepEqual(badStatus.sourceAt, [8, 44]);
	// Scrubbing back to a working frame clears the late-frame error.
	assert.equal(runtimeErrors.seek(fakeSource, 50), true);
	assert.equal(runtimeErrors.current(), null);
	setPlaybackFrame(50);
	sendMessage({ id: "req-6b", action: "status", revision: rev });
	const healthyStatus = await waitForReply("req-6b");
	assert.equal(healthyStatus.error, undefined);
	assert.equal(healthyStatus.sourceAt, undefined);
	// Returning to a failing frame reports the error again.
	assert.equal(runtimeErrors.seek(fakeSource, 195), false);
	assert.equal(runtimeErrors.current().error, "late boom");
	setPlaybackFrame(0);
	unsub();

	// Fixed revision clears the reported runtime error on scene_status.
	const fixedHarness = makeView({ readyAfterTicks: 0, mountAfterTicks: 0, useReadyFlag: true });
	fixedHarness.editor.view.source.runtimeErrors = createRuntimeErrors("rev-fixed");
	currentEditor = fixedHarness.editor;
	sendMessage({ id: "req-7", action: "status", revision: "rev-fixed" });
	const fixedStatus = await waitForReply("req-7");
	assert.equal(fixedStatus.error, undefined);
	assert.equal(fixedStatus.sourceAt, undefined);
}

console.log("PASS live-preview waits boundedly for shot camera readiness, cancels on revision change, and times out cleanly");
