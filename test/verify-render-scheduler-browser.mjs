#!/usr/bin/env node
import assert from "node:assert/strict";
import { cameraBrowser } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
const frames = (count) => b.evaluate(`new Promise(resolve => {
	let left = ${count};
	const tick = () => {
		if (left-- <= 0) resolve(true);
		else requestAnimationFrame(tick);
	};
	tick();
})`);
try {
	await b.navigate(b.base);
	await b.waitFor("document.querySelector('.stage canvas')");
	await frames(4);
	assert.ok(await b.evaluate("window.__cozyclayRenderStats"), "the editor mounted its render scheduler");
	await frames(4);
	const idleBefore = await b.evaluate("window.__cozyclayRenderStats()");
	await frames(2);
	const idleAfter = await b.evaluate("window.__cozyclayRenderStats()");
	assert.equal(idleAfter.active, false, "the idle viewport leaves the scheduler inactive");
	assert.equal(idleAfter.idle, true, "the idle viewport has no queued scheduler RAF");
	assert.equal(idleAfter.schedulerTicks, idleBefore.schedulerTicks, "idle frames do not add scheduler ticks");

	await b.evaluate("window.dispatchEvent(new CustomEvent('cozyclay-render-activity', { detail: true }))");
	await frames(4);
	const active = await b.evaluate("window.__cozyclayRenderStats()");
	assert.equal(active.active, true, "activity starts the scheduler");
	assert.ok(active.schedulerTicks - idleAfter.schedulerTicks >= 4, "activity keeps a responsive display cadence");

	await b.evaluate("window.dispatchEvent(new CustomEvent('cozyclay-render-activity', { detail: false }))");
	await frames(2);
	const released = await b.evaluate("window.__cozyclayRenderStats()");
	assert.equal(released.active, false, "activity release stops the scheduler");
	assert.equal(released.idle, true, "released scheduler returns to idle");
	console.log(JSON.stringify({
		idleTicks: idleAfter.schedulerTicks - idleBefore.schedulerTicks,
		activeTicks: active.schedulerTicks - idleAfter.schedulerTicks,
		measuredFps: Number(active.activeFps.toFixed(1)),
	}));
	console.log("render scheduler browser checks PASS");
} finally {
	b.close();
}

