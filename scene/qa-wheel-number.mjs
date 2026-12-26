// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-wheel-number.mjs
import assert from "node:assert/strict";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const wheel = (at, deltaY, more = {}) => b.mouse("mouseWheel", { x: at.x, y: at.y, deltaX: 0, deltaY, ...more });
const pause = (ms) => b.evaluate(`new Promise(resolve => setTimeout(resolve, ${ms}))`);
// The gesture is over: as in the page, a pause that ran late was the page standing still and is waited for again.
const rest = () => b.evaluate(`(async () => {
	const drawn = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
	for (let late = true; late;) {
		await drawn();
		const due = performance.now() + 480;
		await new Promise(resolve => setTimeout(resolve, 480));
		late = performance.now() - due > 60;
	}
	await drawn();
	await drawn();
})()`);
async function move(at, pixels, more) {
	for (let left = Math.abs(pixels); left > 0; left -= 10) await wheel(at, Math.sign(pixels) * Math.min(10, left), more);
}
// Looking at the page takes time, on a slow one longer than a gesture may pause. What belongs to one swipe is sent with move().
async function swipe(at, pixels, more) {
	await move(at, pixels, more);
	await b.afterPaint();
}
const over = async (selector) => { const at = await b.centre(selector); await b.mouse("mouseMoved", at); return at; };
const mark = (row, axis) => b.evaluate(`(() => {
	const line = [...document.querySelectorAll('.vec3-row')].find(e => e.querySelector('.vec3-label').textContent === '${row}');
	const field = [...line.querySelectorAll('.number-field')].find(e => e.querySelector('.axis').textContent === '${axis}');
	document.querySelectorAll('[data-qa]').forEach(e => e.removeAttribute('data-qa'));
	field.querySelector('input').dataset.qa = 'field';
	field.scrollIntoView({ block: 'center' });
})()`);
const FIELD = "[data-qa=field]";
const value = (selector = FIELD) => b.evaluate(`Number(document.querySelector('${selector}').value)`);
const undo = async () => { await b.key("z", 4); await b.afterPaint(); };

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.tl-crane-knob')");
	await b.click(".tl-shot-block.has-dolly .tl-shot-label");
	await b.waitFor("document.querySelector('.vec3-row')");
	await b.afterPaint();

	// A field in Details: up is more, down is less, one swipe is one undo step, and the camera goes along at once.
	await mark("Position", "Y");
	let at = await over(FIELD);
	const start = await value(), eye = (await b.pose()).pos.y;
	await swipe(at, 80);
	const up = await value();
	assert.ok(up > start, `two fingers up raise it: ${start} -> ${up}`);
	assert.ok((await b.pose()).pos.y > eye, "the camera follows");
	await rest();
	await undo();
	assert.equal(await value(), start);
	await move(at, 80);
	await swipe(at, -40);
	const back = await value();
	assert.ok(back > start && back < up, `and back down in the same swipe: ${back}`);
	await rest();
	await undo();
	assert.equal(await value(), start, "the swipe is one step of the history");
	// The page stands still for longer than a pause, and the fingers go on meanwhile.
	await b.evaluate("setTimeout(() => { const until = performance.now() + 800; while (performance.now() < until); }, 200); true");
	await move(at, 40);
	await new Promise(resolve => setTimeout(resolve, 200));
	await swipe(at, 40);
	assert.ok(await value() > start);
	await rest();
	await undo();
	assert.equal(await value(), start, "still one swipe on a page that stood still");
	await swipe(at, 80);
	await undo();
	assert.equal(await value(), start, "also undone before it has come to rest");
	await rest();

	// Shift is finer. Sideways and a pinch are not meant for the number.
	await swipe(at, 80, { modifiers: 8 });
	const fine = await value() - start;
	assert.ok(fine > 0 && fine < (up - start) / 2, `Shift goes a smaller way: ${fine}`);
	await rest();
	await undo();
	await b.mouse("mouseWheel", { ...at, deltaX: 60, deltaY: 0 });
	await b.mouse("mouseWheel", { ...at, deltaX: 0, deltaY: 60, modifiers: 2 });
	await rest();
	assert.equal(await value(), start);

	// Escape gives the swipe up, the rest of it does nothing, and nothing else is left.
	const title = await b.evaluate("document.querySelector('.tl-shot-block.active').title");
	await b.evaluate(`window.seen = []; window.addEventListener('wheel', () => window.seen.push(Number(document.querySelector('${FIELD}').value)), { capture: true, passive: true }); true`);
	await move(at, 60);
	const pressed = b.escape(); // the fingers do not wait for the key
	await swipe(at, 60);
	await pressed;
	assert.ok(Math.max(...await b.evaluate("window.seen")) > start, "the swipe had changed it");
	assert.equal(await value(), start, "Escape puts it back, and the rest of the swipe does nothing");
	assert.equal(await b.evaluate("document.querySelector('.tl-shot-block.active').title"), title);
	await rest();
	console.log("PASS a swipe over a field: its way, one undo step, Shift, Escape");

	// The numbers of the timeline, and the lens beside the shot picture.
	for (const selector of ["[data-testid=camera-rail-height]", "[data-testid=camera-rail-speed]", "[data-fid=timeline_frames]"]) {
		at = await over(selector);
		const before = await value(selector);
		await swipe(at, 60);
		await rest();
		await b.sample(`Number(document.querySelector('${selector}').value)`, `value > ${before}`);
		await undo();
		assert.equal(await value(selector), before, selector + " is one step back");
	}
	const lens = () => b.evaluate("parseFloat(document.querySelector('.dock-lens-value').textContent)");
	at = await over(".dock-lens-scrub");
	const mm = await lens();
	await swipe(at, 60);
	assert.ok(await lens() > mm);
	await rest();
	await undo();
	assert.equal(await lens(), mm);
	console.log("PASS the camera's height and speed, the timeline's length and the lens");

	// Details still scrolls, whatever lies under the pointer on the way.
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 560, deviceScaleFactor: 1, mobile: false });
	await b.afterPaint();
	const page = await b.evaluate(`(() => {
		let e = document.querySelector('.vec3-row');
		while (e && !(e.scrollHeight > e.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(e).overflowY))) e = e.parentElement;
		e.dataset.qaPage = ''; e.scrollTop = 0;
		window.__numbers = () => [...e.querySelectorAll('input')].map(i => i.value).join();
		return !!e;
	})()`);
	assert.ok(page, "Details is longer than its place here");
	const scrolled = () => b.evaluate("document.querySelector('[data-qa-page]').scrollTop");
	const numbers = await b.evaluate("window.__numbers()");
	// From a gap between the rows, in short swipes with the pointer at rest, until fields have come to lie under it.
	const spot = await b.evaluate(`(() => {
		const page = document.querySelector('[data-qa-page]').getBoundingClientRect(), field = document.querySelector('.vec3-row .number-field').getBoundingClientRect();
		const x = field.x + field.width / 2;
		for (let y = page.bottom - 6; y > page.top; y -= 2) if (!document.elementFromPoint(x, y).closest('.number-field, input, output, .val, .dropdown')) return { x, y };
	})()`);
	await b.mouse("mouseMoved", spot);
	let met = 0;
	for (let i = 0; i < 12; i++) {
		await swipe(spot, 30);
		await pause(220);
		met += await b.evaluate(`!!document.elementFromPoint(${spot.x}, ${spot.y}).closest('.number-field, input')`) ? 1 : 0;
	}
	assert.ok(await scrolled() > 0, "it scrolls");
	assert.ok(met > 0, "a field came to lie under the pointer");
	assert.equal(await b.evaluate("window.__numbers()"), numbers, `no number changes on the way (${met} times one lay under the pointer)`);
	// The hand goes to a field: now that is what it means, and the panel stays.
	await rest();
	await mark("Position", "Y");
	at = await over(FIELD);
	const top = await scrolled(), held = await value();
	await b.evaluate("window.seen = []; true");
	await move(at, 60);
	// The pointer drifts off it: still the same number.
	await swipe({ x: at.x - 70, y: at.y + 40 }, 40);
	const drifted = (await b.evaluate("window.seen"))[6];
	assert.ok(drifted > held && await scrolled() === top, "a field that the pointer went to changes, and the panel stays");
	assert.ok(await value() > drifted, "also when the hand drifts");
	await rest();
	await undo();
	assert.equal(await value(), held);
	console.log("PASS a panel of numbers still scrolls (" + met + " fields passed under the pointer)");
} finally {
	b.close();
}
