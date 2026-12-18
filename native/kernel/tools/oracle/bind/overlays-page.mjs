#!/usr/bin/env node
// The overlays in the page (lane page-overlays): this tree's Studio (the kernel viewport, three.js not mounted) in a
// headless Chrome with WebGPU, each document opened, and the overlays turned on through the page's own modules, as
// the View menu, the Physics box and an agent's draft turn them on: view-ghosts.js setGhostSettings,
// physics-overlay-settings.js setPhysicsOverlay, agent-progress.js publishDraft. The page's bind slot
// (src/kernel/bind/overlays.js) hands them to the session; what is read back is the session's own draw
// (`__cozyclayKernelView.draw()`, view.draw) and paint record, the page's errors and its WebGL contexts.
//
//   node overlays-page.mjs <docs dir> <out dir> [--port 5674] [--cdp 5675] [--count 3]
import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5674)), cdpPort = Number(opt("--cdp", 5675)), count = Number(opt("--count", 3));
const studioUrl = `http://127.0.0.1:${port}/app/`;
mkdirSync(outDir, { recursive: true });
const files = readdirSync(docsDir).filter((n) => /\.cclayproject$/.test(n) && !/requests|req-/.test(n)).sort().slice(0, count);

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });
const errors = [];
await cdp.send("Runtime.enable");
cdp.listen((m) => { if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails?.exception?.description?.slice(0, 200) ?? "exception"); });

/** What the session draws now: its overlay items by kind (page.js DRAW shape), the figures, the paint record. */
const READ = `(async () => {
	const k = window.__cozyclayKernelView; if (!k) return { kernel: false };
	const d = k.draw(); const items = d?.items ?? [];
	const kind = (it) => it.layers === 32 && it.kind === "SkinnedMesh" ? "ghost" : it.kind === "Sprite" && it.renderOrder === 1000 ? "label" : it.layers === 8 && (it.renderOrder === 70 || it.renderOrder === 71) ? "physics" : it.layers === 32 && it.kind === "Mesh" && it.renderOrder >= 40 && it.renderOrder < 64 && !Object.keys(it.owner ?? {}).length ? "prop" : it.owner?.characterPick !== undefined ? "figure" : "other";
	const by = {}; for (const it of items) by[kind(it)] = (by[kind(it)] ?? 0) + 1;
	const paint = await k.paint();
	const gl = [...document.querySelectorAll("canvas")].filter((c) => { try { return !!(c.getContext && c.__gl); } catch { return false; } }).length;
	return { kernel: true, info: k.info(), items: items.length, by, paint: paint?.last ?? paint, slot: window.__cozyclayKernelOverlays ?? null, three: Boolean(window.THREE || window.__THREE__), webgl: gl };
})()`;

const rows = [];
for (const n of files) {
	const id = basename(n).replace(/\.cclayproject$/, "");
	const row = { id, shows: {} };
	try {
		await open(cdp, studioUrl, join(docsDir, n));
		await sleep(1500);
		await settle(cdp, 6);
		row.shows.rest = await cdp.evaluate(READ);
		await cdp.evaluate(`import("/src/view-ghosts.js").then((m) => m.setGhostSettings({ mode: "step", count: 3, step: 4 }))`);
		await sleep(600); await settle(cdp, 4);
		row.shows.ghosts = await cdp.evaluate(READ);
		await cdp.evaluate(`import("/src/view-ghosts.js").then((m) => m.setGhostSettings({ mode: "off" }))`);
		await cdp.evaluate(`import("/src/physics-overlay-settings.js").then((m) => m.setPhysicsOverlay({ all: true }))`);
		await sleep(600); await settle(cdp, 4);
		row.shows.physics = await cdp.evaluate(READ);
		await cdp.evaluate(`import("/src/physics-overlay-settings.js").then((m) => m.setPhysicsOverlay({ all: false }))`);
		// an agent's draft of the active character: its installed take as the kernel answers it is not a compiled take
		// in this page (the motion domain holds it), so the motion domain's take is handed over as publishDraft gets it
		await cdp.evaluate(`(async () => { const m = await import("/src/agent-progress.js"), c = window.__cozyclay; const id = c.activeChar?.id ?? c.characters?.[0]?.id; m.publishDraft(id, { take: c.motion, installed: false, qa: { total: 2, groups: [] } }); })()`);
		await sleep(800); await settle(cdp, 4);
		row.shows.draft = await cdp.evaluate(READ);
		await cdp.evaluate(`import("/src/agent-progress.js").then((m) => m.clearProgress())`);
		const shot = await cdp.send("Page.captureScreenshot", { format: "png" });
		writeFileSync(join(outDir, `${id}.png`), Buffer.from(shot.data, "base64"));
	} catch (e) { row.error = String(e?.message ?? e).slice(0, 300); }
	row.errors = errors.splice(0);
	rows.push(row);
	console.log(id, JSON.stringify(Object.fromEntries(Object.entries(row.shows).map(([k, v]) => [k, v.by]))), row.error ?? "", row.errors.length ? `errors ${row.errors.length}` : "");
}
writeFileSync(join(outDir, "page.json"), JSON.stringify(rows, null, 1));
stop();
process.exit(0);
