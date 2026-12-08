#!/usr/bin/env node
// The recorded cases replayed on the Studio page served with the page switch on (COZYCLAY_KERNEL_VIEW=1): the same
// concrete events as oracle.mjs replay, into a fresh headless browser per project, read twice after every step: what
// the three.js viewport shows (page.js STATE, as oracle.mjs writes it) and what the viewport's Rust session shows
// (window.__cozyclayKernelView, src/kernel/view-shadow.js), which took the same events through the page's own DOM
// listeners. The session is opened on the page's setup and start state once the project has settled. For a human
// project the page's document kernel (src/kernel/human-kernel.js) is asked whether it holds the page's scene.
// Writes <out>/page/<id>.json and <out>/kernel/<id>.json in the oracle's shape; compare.mjs judges each against js-a.
// Usage: node replay-switch.mjs <projects> <cases> <out> [--port 5675] [--cdp 5676] [--shard i/n] [--only id]
import { mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "../studio.mjs";
import { SETUP, STATE, CAMERA_ONLY, DRAW } from "../page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [projectsDir, casesDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5675)), cdpPort = Number(opt("--cdp", 5676)), only = opt("--only", null);
const [shard, shards] = opt("--shard", "0/1").split("/").map(Number);
const studioUrl = `http://127.0.0.1:${port}/app/`;

async function send(cdp, event) {
	if (event.type === "frame") return cdp.evaluate(`window.__cozyclay.scrub(${event.frame})`);
	if (event.type === "mouseWheel") return cdp.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: event.x, y: event.y, deltaX: 0, deltaY: event.deltaY, modifiers: event.modifiers ?? 0 });
	if (event.type.startsWith("mouse")) return cdp.send("Input.dispatchMouseEvent", { type: event.type, x: event.x, y: event.y, button: event.button, buttons: event.buttons, clickCount: event.clickCount ?? 0, modifiers: event.modifiers ?? 0 });
	return cdp.send("Input.dispatchKeyEvent", { type: event.type, code: event.code, key: event.key, windowsVirtualKeyCode: event.windowsVirtualKeyCode, nativeVirtualKeyCode: event.windowsVirtualKeyCode, modifiers: event.modifiers ?? 0 });
}
async function still(cdp) {
	let last = null, same = 0;
	const deadline = Date.now() + 5000;
	while (Date.now() < deadline) {
		await settle(cdp, 1);
		const now = JSON.stringify(await cdp.evaluate(CAMERA_ONLY));
		same = now === last ? same + 1 : 0;
		last = now;
		if (same >= 5) return true;
	}
	return false;
}
/** oracle.mjs play: the page's in-drag moves two frames after each move, then settled and still. */
async function play(cdp, events) {
	const moves = [];
	let pressed = false;
	for (const event of events) {
		await send(cdp, event);
		if (event.type === "mousePressed") pressed = true;
		if (event.type === "mouseReleased") pressed = false;
		if (event.type === "mouseMoved" && pressed) { await settle(cdp, 2); moves.push(await cdp.evaluate(CAMERA_ONLY)); }
	}
	await settle(cdp, 3);
	await still(cdp);
	return moves;
}
const KERNEL = (expr) => `(() => { const k = window.__cozyclayKernelView; if (!k) throw new Error("no kernel view on the page (switch off?)"); return ${expr}; })()`;
function thin(state, before) {
	const text = JSON.stringify(state.doc);
	return { state: before && before === text ? { ...state, doc: "same" } : state, text };
}

const files = readdirSync(projectsDir).filter(n => n.endsWith(".cclayproject")).sort().filter((_, i) => i % shards === shard).filter(n => !only || n.startsWith(only));
for (const sub of ["page", "kernel"]) mkdirSync(join(outDir, sub), { recursive: true });
const log = [];
for (const name of files) {
	const id = basename(name, ".cclayproject"), t0 = Date.now();
	if (!existsSync(join(casesDir, `${id}.json`))) continue;
	const children = [], cleanups = [];
	let cdp = null;
	try {
		cdp = await launch({ cdpPort, children, cleanups });
		await open(cdp, studioUrl, join(projectsDir, name));
		await still(cdp);
		const kase = JSON.parse(readFileSync(join(casesDir, `${id}.json`), "utf8"));
		// the session's module loads beside the page (view-shadow.js): wait for its hook, at most 30 s
		for (let t = Date.now(); !(await cdp.evaluate("Boolean(window.__cozyclayKernelView)")); await sleep(200)) if (Date.now() - t > 30000) throw new Error("no kernel view on the page (switch off?)");
		const setup = await cdp.evaluate(SETUP);
		const start = await cdp.evaluate(STATE);
		const kstart = await cdp.evaluate(KERNEL(`k.open(${JSON.stringify(setup)}, ${JSON.stringify(start)})`));
		const page = { id, setup, start, draws: [], steps: [] }, kernel = { id, setup, start: kstart, draws: [], steps: [] };
		const frames = [...new Set([0, Math.floor((setup.frameCount - 1) / 2), Math.max(0, setup.frameCount - 1)])];
		for (const frame of frames) {
			await send(cdp, { type: "frame", frame });
			await settle(cdp, 3);
			page.draws.push(await cdp.evaluate(DRAW));
			kernel.draws.push(await cdp.evaluate(KERNEL("k.draw()")));
		}
		await send(cdp, { type: "frame", frame: 0 });
		await settle(cdp, 3);
		await cdp.evaluate(KERNEL("k.takeMoves()"));
		let pb = JSON.stringify(start.doc), kb = JSON.stringify(kstart.doc);
		const docKernel = [];
		for (const step of kase.inputs) {
			const moves = await play(cdp, step.events);
			const p = thin(await cdp.evaluate(STATE), pb), k = thin(await cdp.evaluate(KERNEL("k.state()")), kb);
			pb = p.text; kb = k.text;
			const prow = { gesture: step.gesture, state: p.state, moves }, krow = { gesture: step.gesture, state: k.state, moves: await cdp.evaluate(KERNEL("k.takeMoves()")) };
			if (step.gesture.kind === "frame") { prow.draw = await cdp.evaluate(DRAW); krow.draw = await cdp.evaluate(KERNEL("k.draw()")); }
			page.steps.push(prow);
			kernel.steps.push(krow);
			// the page's document kernel (human projects under the switch; box projects always): [] when it holds the page's scene
			docKernel.push(await cdp.evaluate("window.__cozyclayKernel ? window.__cozyclayKernel.equal().length : null"));
		}
		writeFileSync(join(outDir, "page", `${id}.json`), JSON.stringify(page));
		writeFileSync(join(outDir, "kernel", `${id}.json`), JSON.stringify(kernel));
		const info = await cdp.evaluate(KERNEL("k.info()"));
		log.push({ id, ok: true, ms: Date.now() - t0, kernelInputs: info.inputs, kernelFailed: info.failed, docKernel });
	} catch (error) {
		log.push({ id, ok: false, ms: Date.now() - t0, error: String(error?.message ?? error) });
		console.error(`${id}: ${error?.message ?? error}`);
	} finally {
		try { cdp?.close(); } catch { /* closed */ }
		for (const child of children) try { child.kill(); } catch { /* gone */ }
		await sleep(300);
		for (const c of cleanups.reverse()) try { c(); } catch { /* best effort */ }
	}
}
writeFileSync(join(outDir, `log-${shard}-of-${shards}.json`), JSON.stringify(log, null, 1));
console.log(JSON.stringify({ shard: `${shard}/${shards}`, cases: log.length, ok: log.filter(l => l.ok).length, ms: log.reduce((n, l) => n + l.ms, 0) }));
