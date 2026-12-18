// The browser and the app use the same event contract. Exercise the shipped module on
// a saved scene, comparing the compact path to a client that always asks for full state.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { studioModule } from "../../src/kernel/wasm-file.js";
import { loadViewWasm } from "../../src/kernel/view-wasm.js";
import { kernelCanvas } from "../../src/kernel/view-canvas.js";
import { viewOutput } from "../../src/kernel/view-output.js";
import { viewEvent } from "../../src/kernel/view-events.js";

{
	const file = "viewport/cc_viewport_bg.wasm";
	const [first, second] = await Promise.all([studioModule(), studioModule()]);
	assert.equal(first, second, "the two instances share one compilation");
	const names = WebAssembly.Module.exports(first).map(entry => entry.name);
	for (const name of ["cc_alloc", "cc_free", "cc_handle", "call", "paint"]) assert.ok(names.includes(name), name);
	const bytes = readFileSync(new URL("../../src/kernel/" + file, import.meta.url));
	assert.ok(WebAssembly.validate(bytes), file);
	for (const path of ["/Users/", "/home/", ".cargo/registry/", "\\Users\\", ".cargo\\registry\\"]) {
		assert.equal(bytes.includes(path), false, file + " includes " + path);
	}
}

const { view } = await loadViewWasm();
const { scenes } = JSON.parse(readFileSync(new URL("../../native/kernel/fixtures/01-sit-walk.cclayproject", import.meta.url)));
const { activeSceneId } = scenes;
const scene = scenes.scenes.find(s => s.id === activeSceneId);
const state = {
	cameras: { editor: null, active: null, shot: null, plan: null }, activeIs: "editor",
	lookThroughShot: false, frame: 0, playing: false, selection: [], handles: [], charHandles: [],
	history: null, cursor: "", doc: { activeSceneId, scene },
};
const setup = { window: [1280, 800], dpr: 1, canvas: [0, 0, 1280, 800], buffer: [1280, 800], mainPane: [0, 0, 1280, 800], insetPane: null, lookThroughShot: false, frameCount: 240 };
const event = (name, events) => view("view.event", { view: name, events, cameraOnly: name === "compact", reuseDoc: name === "compact" });
for (const altKey of [false, true]) {
	const button = altKey ? 0 : 2;
	const pointer = (type, x) => viewEvent({ type, x, clientX: x, clientY: 400, button, buttons: type === "pointerup" ? 0 : altKey ? 1 : 2, altKey, pointerType: "mouse" });
	const open = name => view("view.open", { view: name, state, setup, planZoom: 1 });
	open("full");
	open("compact");
	const both = events => [event("full", events), event("compact", events)];
	const speed = both([{ type: "flySpeed", speed: 2 }]);
	assert.equal(speed[0].flySpeed, 2);
	const [start, press] = both([pointer("pointerdown", 640)]);
	assert.ok(press.navigating);
	assert.deepEqual(press, start);
	if (!altKey) {
		const [full, small] = both([viewEvent({ type: "wheel", clientX: 640, clientY: 400, deltaY: -100 })]);
		assert.equal(full.flySpeed, 2.2, "right drag wheel starts at the typed speed");
		assert.deepEqual(full, small);
	}
	for (let x = 642; x <= 680; x += 2) {
		const [full, small] = both([pointer("pointermove", x)]);
		assert.ok(small.navigating);
		assert.equal(small.state, undefined);
		assert.deepEqual(small.moves.at(-1), full.state.cameras.editor);
		assert.deepEqual(small.moves, full.moves);
		assert.equal(small.cursor, full.state.cursor);
		assert.ok(JSON.stringify(small).length * 4 < JSON.stringify(full).length);
	}
	const [frame, mixed] = both([{ type: "frame", frame: 2 }, pointer("pointermove", 682)]);
	assert.deepEqual(mixed, frame, "a scrub while navigating still sends the document");
	const [held, lost] = both([{ ...pointer("pointermove", 684), buttons: 0 }]);
	assert.ok(held.state.doc);
	assert.deepEqual(lost, held, "zero buttons during an active drag is not a hover");
	const [end, up] = both([pointer("pointerup", 684)]);
	assert.deepEqual(up, end);
	assert.equal(up.navigating, false);
	assert.notDeepEqual(end.state.cameras.editor.quaternion, start.state.cameras.editor.quaternion);
	assert.deepEqual(up.state.doc, start.state.doc);
	const tool = on => event("compact", [{ type: "tool", name: "measure", pageLabel: true, on }]);
	assert.equal(tool(true).rulerPoints, 0);
	assert.equal(tool(false).rulerPoints, null);
	const position = [0.25, 2.5, 4], yaw = 0.125, pitch = -0.25;
	const before = view("view.state", { view: "compact" }).state.cameras.shot;
	const frameEditor = view("view.camera", { view: "compact", op: "editorShow", args: [{ position, yaw, pitch }] });
	assert.equal(frameEditor.value, true);
	const after = view("view.state", { view: "compact" }).state.cameras;
	assert.deepEqual(after.editor.position, position);
	assert.deepEqual(after.shot, before, "framing the editor preserves the recorded shot");
	assert.ok(Math.abs(after.editor.world[9] + Math.sin(pitch)) < 1e-6);
	for (const name of ["full", "compact"]) view("view.close", { view: name });
}
console.log("PASS right drag and Alt-orbit preserve the camera, document, release, and scrub semantics");

// The clock consumer only reads its counters. The display consumes every state field
// except the document it already has. Full responses remain the public default.
{
	const full = "playback-full", compact = "playback-compact";
	const open = name => view("view.open", { view: name, state, setup, planZoom: 1 });
	const start = open(full);
	assert.deepEqual(open(compact).state, start.state);
	const round = p => {
		const { state: expected, ...counters } = view("view.tick", { ...p, view: full });
		const receipt = view("view.tick", { ...p, view: compact, clockOnly: true });
		assert.deepEqual(receipt, counters);
		assert.deepEqual(view("view.state", { view: compact }).state, expected);
		return receipt;
	};
	for (const params of [
		{ now_ms: 0, playing: true, fps: 24 }, { now_ms: 17 }, { now_ms: 250 }, { now_ms: 500, frame: 239 },
		{ now_ms: 530, playing: false, frame: 3 }, { now_ms: 700, playing: true, preview_end: 6 }, { now_ms: 1000 },
	]) round(params);

	const send = (name, events) => view("view.event", { view: name, events, reuseDoc: name === compact });
	let doc = start.state.doc;
	const hover = viewEvent({ type: "pointermove", clientX: 520, clientY: 380, buttons: 0 });
	const wheel = viewEvent({ type: "wheel", clientX: 640, clientY: 400, deltaY: -20 });
	const scrub = n => ({ type: "frame", frame: n });
	for (const events of [
		[scrub(1)], [scrub(2), scrub(3)], [scrub(95)], [scrub(239)], [scrub(0)],
		[hover], [wheel], [scrub(18), hover], [hover, wheel, scrub(27), hover],
	]) {
		const expected = send(full, events);
		const { sameDoc, ...update } = send(compact, events);
		assert.equal(sameDoc, true);
		assert.equal(Object.hasOwn(update.state, "doc"), false);
		update.state.doc = doc;
		assert.deepEqual(update, expected);
	}
	const previous = send(full, [hover]);
	assert.ok(previous.state.doc);
	assert.ok(send(compact, [hover]).sameDoc);
	for (const events of [
		[], [scrub(7), { type: "blur" }], [hover, { type: "select", id: "" }, wheel],
		[{ ...hover, buttons: 1 }], [{ ...hover, buttons: undefined }], [{ type: "rawKeyDown", key: "Escape", code: "Escape" }],
	]) {
		const expected = send(full, events);
		assert.ok(expected.state.doc);
		assert.deepEqual(send(compact, events), expected, "ambiguous or editable events must return the full document");
	}
	doc = { ...doc, scene: { ...doc.scene, name: "Updated during playback" } };
	for (const name of [full, compact]) view("view.doc", { view: name, doc });
	const frames = [scrub(8), hover, wheel];
	const partial = send(compact, frames);
	assert.equal(partial.sameDoc, true);
	assert.deepEqual({ ...partial.state, doc }, send(full, frames).state);
	for (const name of [full, compact]) view("view.close", { view: name });
}
console.log("PASS compact clock, playhead, hover and wheel responses preserve state across edits, loops and preview end");

// A slow device must not queue every pointer sample or skip the release frame.
const savedDocument = globalThis.document;
try {
	const canvas = {
		dataset: {}, style: {}, remove() {},
		getBoundingClientRect: () => ({ width: 1024, height: 600 }),
	};
	globalThis.document = { createElement: () => canvas };
	let position = 0;
	const painted = [], fences = [];
	const painter = kernelCanvas({
		host: { appendChild() {} }, view: "busy",
		kernel: {
			attach() {}, present() { painted.push(position); },
			frameDone: () => new Promise(resolve => fences.push(resolve)),
		},
	});
	const started = painter.request();
	await Promise.resolve();
	for (let n = 1; n <= 120; n++) {
		position = n;
		assert.equal(painter.request(), started);
	}
	assert.deepEqual(painted, [0]);
	fences.shift()();
	await Promise.resolve();
	await Promise.resolve();
	assert.deepEqual(painted, [0, 120]);
	fences.shift()();
	await painter.idle();
	position = 121;
	painter.request();
	position = 122;
	painter.request();
	painter.remove();
	await Promise.resolve();
	fences.shift()();
	await painter.idle();
	assert.deepEqual(painted, [0, 120, 121], "no queued repaint after unmount");
} finally {
	if (savedDocument === undefined) delete globalThis.document;
	else globalThis.document = savedDocument;
}
console.log("PASS slow GPU retains the latest camera frame and stops at unmount");

// A thumbnail read may observe device loss before the periodic watcher. The
// open and save reads must wait for the same device, even during a retry.
const navigatorDescriptor = Object.getOwnPropertyDescriptor(globalThis, "navigator");
let output;
try {
	Object.defineProperty(globalThis, "navigator", { configurable: true, value: { gpu: {} } });
	const events = [];
	let lost = false, starts = 0, resume;
	const kernel = {
		async startGpu() {
			if (++starts > 1) await new Promise(resolve => { resume = resolve; });
			lost = false;
			return { generation: starts };
		},
		paint(view) {
			assert.equal(lost, false);
			return { view, generation: starts };
		},
	};
	output = viewOutput({
		kernel, view: "busy", opened: () => true, gpuLost: () => lost,
		recovery: () => ({ lost: () => events.push("lost"), restored: () => events.push("restored") }),
		painter: { request() {}, idle() {}, remove() {} },
	});
	await output.painted();
	assert.equal(starts, 1);
	lost = true;
	const reads = [output.snapshot(), output.snapshot()];
	assert.equal(starts, 2);
	assert.deepEqual(events, ["lost"]);
	resume();
	assert.deepEqual(await Promise.all(reads), Array(2).fill({ view: "busy", generation: 2 }));
	assert.deepEqual(events, ["lost", "restored"]);
	output.remove();
	lost = true;
	assert.equal(await output.snapshot(), null);
	assert.equal(starts, 2, "an unmounted viewport does not restart the device");
	output = null;
} finally {
	output?.remove();
	if (navigatorDescriptor) Object.defineProperty(globalThis, "navigator", navigatorDescriptor);
	else delete globalThis.navigator;
}
console.log("PASS simultaneous project reads share one recovery after device loss");
