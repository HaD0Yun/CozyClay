#!/usr/bin/env node
// Gizmo drag smoothness, the base page against this one: a box project (fixture 01-sit-walk), one object selected in
// the outliner, its move gizmo's x handle pressed and dragged by 200 pointer moves (CDP Input, one every 20 ms), then
// released. For each move the page records the time from the pointer event to the end of the next animation frame
// (requestAnimationFrame, then a task after it: the frame the move was drawn in). Prints the median, p90, max and the
// time from the release to the page settling (the kernel's patch on this side). STUDIO_URL names the page.
import { writeFileSync } from "node:fs";
import { openBrowser, loadStudio, fixture, waitFor } from "./browser-harness.mjs";

const OUT = process.env.OUT ?? `notes-ui/drag-timing-${process.env.LABEL ?? "run"}.json`;
const MOVES = 200;
const b = await openBrowser();
let failed = null, result = null;
try {
	await loadStudio(b.cdp, fixture("01-sit-walk"));
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 3000))");
	const kernel = await b.cdp.evaluate("window.__cozyclayKernel?.bridge.mode ?? 'none'");
	const id = await b.cdp.evaluate(`window.__cozyclay.objects[0].id`);
	await b.cdp.evaluate(`document.querySelector('[data-node-id="props"] .hierarchy-toggle')?.click()`);
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 400))");
	await b.cdp.evaluate(`document.querySelector('[data-node-id="object:${id}"] .hierarchy-row')?.click()`);
	// the editor camera looks at the object, so its gizmo is on screen
	await b.cdp.evaluate(`(() => { const o = window.__cozyclay.objects.find(o => o.id === ${JSON.stringify(id)}); window.__cozyclay.frameEditorCam({ x: o.x + 2, y: 1.8, z: o.z + 3 }, { x: o.x, y: 0.4, z: o.z }); })()`);
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 500))");
	if (process.env.SHOT) { await b.cdp.evaluate("new Promise(r => setTimeout(r, 500))"); writeFileSync(process.env.SHOT, Buffer.from((await b.cdp.send("Page.captureScreenshot", { format: "png" })).data, "base64")); console.log(JSON.stringify(await b.cdp.evaluate("window.__gizmoHandles?.()"))); }
	const handle = await waitFor("gizmo x handle", () => b.cdp.evaluate("window.__gizmoHandles?.().find(h => h.axis === 'x')"), { timeoutMs: 20000 });
	await b.cdp.evaluate(`(() => {
		window.__dragTimes = [];
		window.addEventListener("pointermove", event => {
			if (!event.buttons) return;
			const at = event.timeStamp;
			requestAnimationFrame(() => setTimeout(() => window.__dragTimes.push(performance.now() - at), 0));
		}, true);
	})()`);
	const before = await b.cdp.evaluate(`window.__cozyclay.objects.find(o => o.id === ${JSON.stringify(id)}).x`);
	const mouse = (type, x, y, buttons) => b.cdp.send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1 });
	// hover first: the gizmo picks its axis on hover
	await b.cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: handle.x - 2, y: handle.y, button: "none", buttons: 0 });
	await b.cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: handle.x, y: handle.y, button: "none", buttons: 0 });
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 100))");
	await mouse("mousePressed", handle.x, handle.y, 1);
	for (let i = 1; i <= MOVES; i++) {
		await mouse("mouseMoved", handle.x + i * 1.2, handle.y, 1);
		await b.cdp.evaluate("new Promise(r => setTimeout(r, 20))");
	}
	const released = await b.cdp.evaluate("performance.now()"), target = await b.cdp.evaluate("window.__cozyclayKernel?.bridge.revision ?? null");
	await mouse("mouseReleased", handle.x + MOVES * 1.2, handle.y, 0);
	const settle = await b.cdp.evaluate(`new Promise(resolve => { const start = ${released}; const k = window.__cozyclayKernel; const target = ${target}; const tick = () => { if (!k || (k.bridge.revision > target && k.equal().length === 0)) resolve(performance.now() - start); else if (performance.now() - start > 5000) resolve(-1); else requestAnimationFrame(tick); }; tick(); })`);
	const after = await b.cdp.evaluate(`window.__cozyclay.objects.find(o => o.id === ${JSON.stringify(id)}).x`);
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 1000))");
	const kernelAfter = await b.cdp.evaluate("window.__cozyclayKernel ? { revision: window.__cozyclayKernel.bridge.revision, differences: window.__cozyclayKernel.equal().length, syncMs: window.__cozyclayKernel.bridge.syncTimes() } : null");
	const times = (await b.cdp.evaluate("window.__dragTimes")).sort((x, y) => x - y);
	const q = p => times[Math.min(times.length - 1, Math.floor(p * times.length))];
	result = { url: process.env.STUDIO_URL, kernel, object: id, moved: [before, after], samples: times.length, medianMs: q(0.5), p90Ms: q(0.9), maxMs: times.at(-1), releaseToSettledMs: settle, kernelAfter };
	console.log(JSON.stringify(result));
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ result, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
