// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-height-drag.mjs
import assert from "node:assert/strict";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const field = "[data-testid=camera-rail-height]";
// The number beside the curve is the document's own; the knob shows what the hand holds.
const height = () => b.evaluate(`Number(document.querySelector('${field}').value)`);
const eye = async () => (await b.pose()).pos.y;
const saved = shot => b.evaluate(`${savedScene}?.shotDocument.shots[${shot}].camera.craneHeight.points.map(point => point.height)`);
const selected = () => b.evaluate("document.querySelector('.app').dataset.workflow ?? document.querySelector('.tl-shot-block.active')?.title");
const move = (at, dy) => b.mouse("mouseMoved", { x: at.x, y: at.y + dy, button: "left", buttons: 1 });
async function press(at) {
	await b.mouse("mouseMoved", at);
	await b.mouse("mousePressed", { ...at, button: "left", buttons: 1, clickCount: 1 });
	await b.afterPaint();
}
async function release(at, dy) {
	await b.mouse("mouseReleased", { x: at.x, y: at.y + dy, button: "left", buttons: 0, clickCount: 1 });
	await b.afterPaint();
}
const settle = async () => { await b.afterPaint(); await b.afterPaint(); };

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.tl-crane-knob')");
	await b.afterPaint();
	const knob = () => b.centre(".tl-shot-block.has-dolly .tl-crane-knob");

	// Picked: the shot stands at its first frame, where this point is the camera's height.
	let at = await knob();
	await press(at);
	await release(at, 0);
	await settle();
	const start = await height(), eyeStart = await eye(), mode = await selected();

	// The camera follows while the hand still holds the point, step by step, and letting go changes nothing more.
	at = await knob();
	await press(at);
	const seen = [];
	for (const dy of [-10, -20, -30]) {
		await move(at, dy);
		await settle();
		seen.push([await height(), await eye()]);
	}
	assert.ok(seen.every(([h], i) => h > (i ? seen[i - 1][0] : start)), "the height rises with the hand: " + JSON.stringify([start, seen]));
	for (const [h, y] of seen) assert.ok(Math.abs((y - eyeStart) - (h - start)) < 0.02, "the camera is at the held height: " + JSON.stringify([eyeStart, start, seen]));
	await release(at, -30);
	await settle();
	const [heldHeight, heldEye] = seen.at(-1);
	assert.ok(Math.abs(await height() - heldHeight) < 1e-6 && Math.abs(await eye() - heldEye) < 1e-4, "no jump on letting go");

	// One step back, one step forth, however many moves the drag had.
	await b.key("z", 4);
	await settle();
	assert.equal(await height(), start, "one undo takes the whole drag back");
	assert.ok(Math.abs(await eye() - eyeStart) < 1e-4);
	await b.key("z", 12);
	await settle();
	assert.equal(await height(), heldHeight, "one redo brings it again");
	console.log("PASS the camera follows the height curve while it is dragged, in one undo step");

	// Given up with the button still down, in each way there is: all of it goes back, and the hand has let go.
	const giveUp = {
		escape: () => b.escape(),
		undo: () => b.key("z", 4),
		"another window": () => b.evaluate("window.dispatchEvent(new Event('blur'))"),
		"a press the system takes": () => b.evaluate("window.dispatchEvent(new PointerEvent('pointercancel', { bubbles: true, cancelable: true }))"),
	};
	for (const [how, act] of Object.entries(giveUp)) {
		at = await knob();
		await press(at);
		await move(at, -8);
		await move(at, 25);
		await settle();
		assert.notEqual(await height(), heldHeight, how + ": it moved");
		await act();
		await settle();
		assert.equal(await height(), heldHeight, how + ": back at once");
		await move(at, 45);
		await settle();
		assert.equal(await height(), heldHeight, how + ": the rest of the press does nothing");
		await release(at, 45);
		await settle();
		assert.equal(await height(), heldHeight, how + ": nor does letting go");
		assert.equal(await selected(), mode, how + ": nothing else was given up");
	}
	// Back where it was taken from is no change either: the first undo is still the drag's.
	at = await knob();
	await press(at);
	for (const dy of [-15, 20, 0]) await move(at, dy);
	await release(at, 0);
	await settle();
	assert.equal(await height(), heldHeight);
	await b.key("z", 4);
	await settle();
	assert.equal(await height(), start, "a drag given up is not a step of the history");
	console.log("PASS Escape, undo, a lost press and a drag back to its place leave no trace");

	// A press between the points still adds one, and a sweep there still does not.
	const lane = await b.evaluate(`(() => { const r = document.querySelector('.tl-shot-block.has-dolly .tl-crane-editor-svg').getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`);
	const knobs = () => b.evaluate("document.querySelector('.tl-shot-block.has-dolly').querySelectorAll('.tl-crane-knob').length");
	const spots = await b.evaluate("[...document.querySelector('.tl-shot-block.has-dolly').querySelectorAll('.tl-crane-knob')].map(e => { const r = e.getBoundingClientRect(); return r.x + r.width / 2; })");
	const gap = spots.slice(1).map((x, i) => [x - spots[i], (x + spots[i]) / 2]).sort((p, q) => q[0] - p[0])[0];
	const count = await knobs();
	if (gap[0] > 40 && count < 8) {
		const empty = { x: gap[1], y: lane.y + lane.h / 2 };
		await b.drag(empty, 0, -14);
		assert.equal(await knobs(), count, "a sweep on empty time adds nothing");
		await press(empty);
		await release(empty, 0);
		await settle();
		assert.equal(await knobs(), count + 1, "a click there adds a point");
		await b.key("z", 4);
		await settle();
	}

	// Another shot's curve, taken straight away.
	const other = await b.evaluate(`[...document.querySelectorAll('.tl-shot-block')].findIndex((e, i) => i > 0 && !e.classList.contains('active') && e.querySelector('.tl-crane-knob'))`);
	assert.ok(other > 0, "the scene has a second ride");
	const from = await saved(other);
	const there = await b.evaluate(`(() => { const r = document.querySelectorAll('.tl-shot-block')[${other}].querySelector('.tl-crane-knob').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
	await press(there);
	await settle();
	const low = await height();
	await move(there, -12);
	await move(there, -24);
	await settle();
	const high = await height();
	assert.ok(high > low, "it follows there too");
	await release(there, -24);
	await b.sample(`${savedScene}?.shotDocument.shots[${other}].camera.craneHeight.points[0].height`, `Math.abs(value - ${high}) < 0.006`);
	await b.key("z", 4);
	await b.sample(`${savedScene}?.shotDocument.shots[${other}].camera.craneHeight.points[0].height`, `Math.abs(value - ${from[0]}) < 1e-6`);
	console.log("PASS adding a point and dragging the curve of another shot");
} finally {
	b.close();
}
