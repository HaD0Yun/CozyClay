// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-speed-drag.mjs
import assert from "node:assert/strict";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const move = (at, dy) => b.mouse("mouseMoved", { x: at.x, y: at.y + dy, button: "left", buttons: 1 });
const settle = async () => { await b.afterPaint(); await b.afterPaint(); };
const eye = async () => { const { pos } = await b.pose(); return [pos.x, pos.y, pos.z]; };
const apart = (p, q) => Math.hypot(...p.map((v, i) => v - q[i]));
// The curve as it is drawn, and whether the document has one: only then is there a way back to constant speed.
const curve = () => b.evaluate("document.querySelector('.tl-shot-block.active .sg-shot.speed .sg-line').getAttribute('points')");
const shaped = () => b.evaluate("!!document.querySelector('[data-testid=camera-speed-reset]')");
async function press(at) {
	await b.mouse("mouseMoved", at);
	await b.mouse("mousePressed", { ...at, button: "left", buttons: 1, clickCount: 1 });
	await b.afterPaint();
}
async function release(at, dy) {
	await b.mouse("mouseReleased", { x: at.x, y: at.y + dy, button: "left", buttons: 0, clickCount: 1 });
	await settle();
}

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.tl-shot-block.has-dolly .sg-shot.speed')");
	await b.afterPaint();
	await b.click(".tl-shot-block.has-dolly .tl-shot-label");
	await settle();
	// Halfway through the ride, where a change of pace moves the camera most.
	await b.evaluate(`(() => {
		const [from, to] = document.querySelector('.tl-shot-block.active').title.match(/(\\d+)–(\\d+)/).slice(1).map(Number);
		window.__cozyclay.setFrame(Math.round((from + to) / 2));
	})()`);
	await settle();
	const spot = await b.evaluate(`(() => { const r = document.querySelector('.tl-shot-block.active .sg-shot.speed svg').getBoundingClientRect(); return { x: r.x + r.width * .22, y: r.y + r.height / 2 }; })()`);
	const stood = await eye(), flat = await curve();
	assert.equal(await shaped(), false);

	await press(spot);
	const seen = [stood];
	for (const dy of [-15, -30, -45]) {
		await move(spot, dy);
		await settle();
		seen.push(await eye());
	}
	assert.ok(seen.slice(1).every((at, i) => apart(at, seen[i]) > 1e-3), "the camera rides on as the hand moves: " + JSON.stringify(seen));
	const held = seen.at(-1);
	await release(spot, -45);
	assert.ok(apart(await eye(), held) < 1e-4, "no jump on letting go");
	const drawn = await curve();
	assert.ok(await shaped());
	await b.key("z", 4);
	await settle();
	assert.ok(apart(await eye(), stood) < 1e-4 && await curve() === flat && !await shaped(), "one undo takes the whole drag back");
	await b.key("z", 12);
	await settle();
	assert.ok(apart(await eye(), held) < 1e-4 && await curve() === drawn, "one redo brings it again");
	console.log("PASS the camera follows the speed curve while it is dragged, in one undo step");

	const giveUp = {
		escape: () => b.escape(),
		undo: () => b.key("z", 4),
		"another window": () => b.evaluate("window.dispatchEvent(new Event('blur'))"),
	};
	for (const [how, act] of Object.entries(giveUp)) {
		await press(spot);
		await move(spot, 12);
		await move(spot, 40);
		await settle();
		assert.ok(apart(await eye(), held) > 1e-3, how + ": it moved");
		await act();
		await settle();
		assert.ok(apart(await eye(), held) < 1e-4 && await curve() === drawn, how + ": back at once");
		await move(spot, 60);
		await settle();
		assert.equal(await curve(), drawn, how + ": the rest of the press does nothing");
		await release(spot, 60);
		assert.ok(apart(await eye(), held) < 1e-4 && await curve() === drawn, how + ": nor does letting go");
		assert.equal(await b.evaluate("!!document.querySelector('.sg-shot.speed .sg-readout')"), false);
	}
	await press(spot);
	await release(spot, 0);
	await b.key("z", 4);
	await settle();
	assert.equal(await curve(), flat, "a click and a drag given up are no steps of the history");
	await b.key("z", 12);
	await settle();
	await b.click("[data-testid=camera-speed-reset]");
	await settle();
	assert.ok(await curve() === flat && apart(await eye(), stood) < 1e-4, "constant speed again");
	console.log("PASS Escape, undo and another window leave the speed curve as it was, and it resets");
} finally {
	b.close();
}
