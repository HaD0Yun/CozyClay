// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-cut-tools.mjs
import assert from "node:assert/strict";
import { restoreCast, cameraBrowser } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const { afterPaint } = b;
const resize = async (width, height) => {
	await b.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
	await afterPaint();
};
const geometry = () => b.evaluate(`[".tl-ruler-lane", ".tl-lane.shots", ".shot-filmstrip", ".sg-shot"].map(selector => {
	const {x, y, width, height} = document.querySelector(selector).getBoundingClientRect();
	return [x, y, width, height];
})`);
const settings = "[data-testid=scene-shot-options]";
const panel = ".tl-camera-advanced:popover-open";
const visible = selector => b.evaluate(`!!document.querySelector('${selector}')?.getClientRects().length`);
const click = async selector => {
	await b.click(selector);
	await afterPaint();
};
const unreachable = () => b.evaluate(`(() => {
	const tools = [
		'.tl-transport button', '.tl-sequencer-actions button',
		'.tl-camera-editor > button', '.tl-lane-action', '.tl-lane-number input',
		'.scene-shot-settings button', '.scene-shot-settings input',
	];
	const toggle = document.querySelector('.tl-toggle').getBoundingClientRect();
	return Array.from(document.querySelectorAll(tools.join(','))).filter(el => {
		const r = el.getBoundingClientRect();
		if (!r.width || !r.height) return false;
		if (el.closest('.tl-head') && !el.closest('[popover]') && r.right > toggle.left) return true;
		return !el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
	}).map(el => el.title || el.className || el.outerHTML);
})()`);
try {
	await resize(1280, 810);
	await b.waitFor("document.querySelector('.shot-filmstrip canvas[data-frame]') && document.querySelector('.tl-crane-knob')");
	await afterPaint();
	const before = await geometry();
	const tones = await b.evaluate(`(() => {
		const color = (selector, key) => getComputedStyle(document.querySelector(selector))[key];
		return [
			color('.tl-frame-box', 'backgroundColor'), color('.tl-playhead', 'backgroundColor'),
			color('.tl-shot-block.active .tl-shot-label', 'backgroundColor'),
			color('.tl-lane-number', 'backgroundColor'),
			color('.tl-crane-knob', 'borderColor')
		];
	})()`);
	for (const tone of tones) {
		const rgb = tone.match(/\d+/g).slice(0, 3);
		assert.equal(new Set(rgb).size, 1, "neutral camera controls: " + tone);
	}
	const aligned = await b.evaluate(`['height', 'speed'].map(lane => {
		const mid = e => { const r = e.getBoundingClientRect(); return r.y + r.height / 2; };
		return Math.abs(mid(document.querySelector('[data-testid=camera-rail-' + lane + ']')) - mid(document.querySelector('.sg-shot.' + lane)));
	})`);
	assert.ok(aligned.every(gap => gap < 2), "each number stands beside its own curve: " + aligned);
	await click(".tl-shot-block.active .tl-shot-label");
	assert.deepEqual(await geometry(), before, "selecting a cut never shrinks or moves the filmstrip");
	assert.ok(await visible(settings));
	const controls = await b.evaluate(`Array.from(document.querySelectorAll('.scene-camera-record button'), el => el.getBoundingClientRect().top)`);
	assert.equal(controls.length, 2);
	assert.equal(controls[0], controls[1]);
	assert.equal(await visible("[data-testid=rail-aim-feel]"), false);
	await click("[data-testid=scene-record-settings]");
	assert.ok(await visible("[data-testid=rail-aim-sensitivity]"));
	await click("[data-testid=scene-record-settings]");
	const aim = "[data-testid=camera-head-follow]";
	const original = await b.evaluate(`document.querySelector('${aim}').checked`);
	await click(aim);
	assert.equal(await b.evaluate(`document.querySelector('${aim}').checked`), !original);
	await click(aim);

	// One click on another shot's point must select that point, even when
	// the playhead and the inspector both change shots in the same event.
	await click(".tl-shot-block:not(.active) .tl-crane-knob:nth-of-type(2)");
	assert.ok(await visible('.tl-shot-block.active .tl-crane-knob[aria-pressed=true]'));
	assert.ok(await visible("[data-testid=camera-point-remove]"), "a picked point can be removed");
	assert.deepEqual(await geometry(), before);
	assert.ok(await visible(".sg-shot.height") && await visible(".sg-shot.speed"), "height and speed are both in sight");
	// A character adds a note button to the same row. Check both layouts.
	await resize(601, 850);
	assert.deepEqual(await unreachable(), []);
	await resize(1280, 810);
	await restoreCast(b);
	await b.click('[data-node-id="character:char-1"] .hierarchy-row');
	await b.waitFor("document.querySelector('[data-testid=timeline-note-add]')");
	await click(".tl-shot-block.active .tl-crane-knob:nth-of-type(2)");
	for (const [width, height] of [[1776, 1236], [1440, 900], [1345, 810], [1280, 810], [1024, 790], [960, 810], [601, 850], [390, 840], [320, 770]]) {
		await resize(width, height);
		assert.ok(await visible("[data-testid=camera-rail-height]"), width + "px point editing");
		assert.ok(await visible("[data-testid=camera-rail-speed]"), width + "px ride speed");
		assert.ok(await visible("[data-testid=sequencer-draw-rail]"), width + "px rail drawing");
		assert.deepEqual(await unreachable(), [], width + "px tools");
		await click(settings);
		assert.ok(await visible(panel));
		assert.ok(await visible(panel + " label small"), "show units");
		assert.deepEqual(await unreachable(), [], width + "px settings");
		await b.escape();
		await afterPaint();
		assert.equal(await visible(panel), false);
	}
	console.log("PASS Stable cuts, point selection, inspector, height/speed and settings with and without a character at nine widths");
} finally {
	b.close();
}
