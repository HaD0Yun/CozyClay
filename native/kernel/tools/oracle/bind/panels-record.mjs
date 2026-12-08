#!/usr/bin/env node
// Lane bind-panels (PORT-BIND.md): the JS reference for panel commits after load. Each project is opened in this tree's
// Studio in a headless Chrome and changed the way its panels and the agent's actions change it after load, through the
// page's own action bus (window.__cozyclay.runStudioAction) and the history keys; after each change the page's state is
// read (screen oracle page.js STATE: cameras, selection, history, the document).
//
//   node panels-record.mjs <projects dir> <out dir> [--port 5890] [--cdp 5891] [--from 0] [--count 87] [--kernel-view]
//
// The changes are the same kinds for every project, chosen from what the project holds (its first object, first shot,
// first cast row), never by project name:
//   timeline+   shot.setTimeline, 48 frames longer            (the timeline's length field)
//   move        object.update { x, z, rot } of the first object (the inspector's position and turn)
//   rename-obj  object.update { name }                        (the inspector's name field)
//   shot-name   shot.rename of the first shot                 (the timeline's shot label)
//   shot-range  shot.setRange, the first shot 12 frames shorter (a shot's edge dragged)
//   duplicate   object.duplicate of the first object          (the Edit menu)
//   undo, redo  Ctrl+Z, Ctrl+Shift+Z                           (the history keys)
//   cast-move   character.move of the first cast row
//   timeline-   shot.setTimeline, 24 frames shorter than at load (shots past it are cut)
//   undo
// Written: <out>/<project>.json { id, start: state, steps: [{ change, action, args, ok, state }] } (no request text).
// With --kernel-view (the page switch COZYCLAY_KERNEL_VIEW=1 on the dev server), each state also carries `kernel`: the
// viewport session's state after view.commit (src/kernel/bind/panels.js commitNow) and the commit's answer.
import { mkdirSync, readdirSync, writeFileSync, existsSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { STATE } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const flags = new Set(argv.filter((a) => a.startsWith("--")));
const [docsDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--") && !["--kernel-view"].includes(argv[i - 1])));
const port = Number(opt("--port", 5890)), cdpPort = Number(opt("--cdp", 5891));
const from = Number(opt("--from", 0)), count = Number(opt("--count", 87));
const kernelView = flags.has("--kernel-view");
if (!docsDir || !outDir) { console.error("usage: node panels-record.mjs <projects dir> <out dir> [--port] [--cdp] [--from] [--count] [--kernel-view]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;

const files = readdirSync(docsDir).filter((n) => /\.(json|cclayproject)$/.test(n) && !/requests|req-/.test(n)).sort().slice(from, from + count);
mkdirSync(outDir, { recursive: true });

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

// the viewport session's panels slot, installed as view-shadow.js installs the bind slots (index.js installAll), on
// the session the page opened by itself; answers the session's view name
const INSTALL = `(async () => {
	const deadline = Date.now() + 30000;
	while (Date.now() < deadline) {
		const k = window.__cozyclayKernelView;
		if (k && k.info().opened) break;
		await new Promise(r => setTimeout(r, 100));
	}
	const k = window.__cozyclayKernelView;
	if (!k || !k.info().opened) return { error: "the kernel view did not open" };
	let view = null;
	for (let i = 1; i <= 16 && !view; i++) { try { k.kernel.view("view.state", { view: "main-" + i }); view = "main-" + i; } catch {} }
	if (!view) return { error: "no open view session" };
	const panels = await import("/src/kernel/bind/panels.js");
	window.__panelsCtx = { view, call: async (method, params) => k.kernel.view(method, { view, ...params }) };
	window.__panelsCommit = (kind) => panels.commitNow(window.__panelsCtx, kind);
	return { view };
})()`;

const key = async (code, modifiers) => {
	await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code, key: "z", windowsVirtualKeyCode: 90, modifiers });
	await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code, key: "z", windowsVirtualKeyCode: 90, modifiers });
};

async function read(kind) {
	await settle(cdp, 4);
	const state = await cdp.evaluate(STATE);
	if (!kernelView) return { state };
	const t0 = Date.now();
	let kernel;
	try { kernel = await cdp.evaluate(kind === "load" ? `window.__panelsCtx.call("view.state", {})` : `window.__panelsCommit(${JSON.stringify(kind)})`); }
	catch (e) { kernel = { error: String(e?.message ?? e).slice(0, 300) }; }
	return { state, kernel, commitMs: Date.now() - t0 };
}

const log = [];
for (const file of files) {
	const id = basename(file).replace(/\.(json|cclayproject)$/, "");
	const outFile = join(outDir, `${id}.json`);
	if (existsSync(outFile)) continue;
	try {
		const t0 = Date.now();
		await open(cdp, studioUrl, join(docsDir, file));
		await cdp.evaluate("window.__cozyclay.scrub(0)");
		let installed = null;
		if (kernelView) installed = await cdp.evaluate(INSTALL);
		const start = await read("load");
		const scene = start.state.doc.scene;
		const obj = (scene.objects ?? []).find((o) => typeof o.id === "string" && !o.attach) ?? null;
		const shot = (scene.shotDocument?.shots ?? [])[0] ?? null;
		const cast = (scene.stage?.characters ?? [])[0] ?? null;
		const fc = Number(scene.shotDocument?.frameCount ?? 360);
		const plan = [
			["timeline+", "shot.setTimeline", { frameCount: Math.min(28800, fc + 48) }],
			obj && ["move", "object.update", { id: obj.id, patch: { x: Number(obj.x ?? 0) + 0.5, z: Number(obj.z ?? 0) - 0.25, rot: Number(obj.rot ?? 0) + 15 } }],
			obj && ["rename-obj", "object.update", { id: obj.id, patch: { name: `${obj.name ?? "Object"} 2` } }],
			shot && ["shot-name", "shot.rename", { shotId: shot.id, name: "Renamed shot" }],
			shot && Number(shot.endFrame) - Number(shot.startFrame) > 24 && ["shot-range", "shot.setRange", { shotId: shot.id, range: { startFrame: Number(shot.startFrame), endFrameExclusive: Number(shot.endFrame) - 11 } }],
			obj && ["duplicate", "object.duplicate", { objectId: obj.id }],
			["undo", "key", 2],
			["redo", "key", 10],
			cast && ["cast-move", "character.move", { characterId: cast.id, x: Number(cast.x ?? 0) + 0.5, z: Number(cast.z ?? 0) }],
			["timeline-", "shot.setTimeline", { frameCount: Math.max(24, fc - 24) }],
			["undo", "key", 2],
		].filter(Boolean);
		const steps = [];
		for (const [change, action, args] of plan) {
			let ok = true, error = null;
			if (action === "key") await key("KeyZ", args);
			else {
				try {
					const receipt = await cdp.evaluate(`Promise.resolve(window.__cozyclay.runStudioAction(${JSON.stringify(action)}, ${JSON.stringify(args)})).then(r => r ? { ok: r.ok !== false, status: r.status ?? null } : { ok: false })`);
					ok = Boolean(receipt?.ok);
				} catch (e) { ok = false; error = String(e?.message ?? e).slice(0, 200); }
			}
			await sleep(150);
			const kind = change === "undo" ? "undo" : change === "redo" ? "redo" : "commit";
			steps.push({ change, action, args, ok, error, ...(await read(kind)) });
		}
		// the page's own kernel bridge (human-kernel.js under the switch): how long its syncs of the same edits took
		const bridgeSync = kernelView ? await cdp.evaluate("window.__cozyclayKernel?.bridge?.syncTimes?.() ?? null") : null;
		writeFileSync(outFile, JSON.stringify({ id, installed, start, steps, bridgeSync, ms: Date.now() - t0 }));
		log.push({ id, ok: true, steps: steps.length, taken: steps.filter((s) => s.ok).length });
		console.log(id, steps.map((s) => `${s.change}:${s.ok ? "ok" : "no"}`).join(" "), `${Date.now() - t0} ms`);
	} catch (e) {
		log.push({ id, ok: false, error: String(e?.message ?? e).slice(0, 200) });
		console.log(id, "failed", String(e?.message ?? e).slice(0, 200));
	}
}
writeFileSync(join(outDir, `log-${from}-${Date.now()}.json`), JSON.stringify(log, null, 1));
stop();
process.exit(0);
