#!/usr/bin/env node
// The overlays' reference (lane page-overlays): the JS viewport of a tree that still mounts three.js (the view ghosts,
// the draft ghost and the physics overlay of App.jsx), recorded in a headless Chrome. Run it from that tree's copy of
// this file, with that tree's dev server on --port.
//
//   node overlays-record.mjs <docs dir> <out dir> [--port 5674] [--cdp 5675] [--only <doc id>] [--look <name>] [--shows a,b] [--frame]
//
// --frame: before the shows, the editor camera travels to the active character as a user brings it there (its tree row
// clicked, F, then Escape), so the pictures show the overlays (the measure's numbers do not need it).
//
// Each document with a take v3 on its active character is opened and, through the page's own modules and QA hooks
// only, shown in these states (each recorded as <out>/<doc>/<show>.json { show, setup, state, draw, overlay } and the
// main pane as <show>.png):
//   ghosts-step     view-ghosts.js setGhostSettings({ mode: "step", count: 3, step: 4 }), playhead at 50 %
//   ghosts-dense    { mode: "step", count: 6, step: 1 }, playhead at 10 %
//   ghosts-keys     { mode: "keys", count: 3 }, playhead at 50 %
//   physics-a       physics-overlay-settings.js setPhysicsOverlay({ all: true }), playhead at 25 %
//   physics-b       the same at 75 %
//   draft           agent-progress.js publishDraft(active, { take: the installed take, qa }) (ghosts and physics off)
//   rest            nothing on, playhead at 50 % (the figure look lane's show)
// `overlay` holds what the overlay hooks answer: the ghost entries and each shown slot's bone world matrices (rig
// traverse order), the physics overlay's drawn parts, the draft ghost's state and its slot's bones and label place.
import { mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { SETUP, STATE, DRAW } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5674)), cdpPort = Number(opt("--cdp", 5675)), only = opt("--only", null), look = opt("--look", null);
const framed = argv.includes("--frame");
const wanted = (opt("--shows", "ghosts-step,ghosts-dense,ghosts-keys,physics-a,physics-b,draft")).split(",");
if (!docsDir || !outDir) { console.error("usage: node overlays-record.mjs <docs dir> <out dir> [--port] [--cdp] [--only] [--look] [--shows]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;

const scenesOf = (doc) => (doc.scenes ?? doc.scenesDocument)?.scenes ?? [];
const files = readdirSync(docsDir).filter((n) => /\.(json|cclayproject)$/.test(n) && !/requests|req-/.test(n)).sort();
const docs = [];
for (const n of files) {
	let doc; try { doc = JSON.parse(readFileSync(join(docsDir, n), "utf8")); } catch { continue; }
	const takes = scenesOf(doc).flatMap((s) => (s.stage?.characters ?? []).filter((c) => c.motionTake)).length;
	if (takes) docs.push({ id: basename(n).replace(/\.(json|cclayproject)$/, ""), file: join(docsDir, n) });
}
const chosen = only ? docs.filter((d) => d.id === only) : docs;
mkdirSync(outDir, { recursive: true });

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

/** What the overlay hooks answer now (numbers only). */
const OVERLAY = `(() => {
	const arr = (m) => Array.from(m.elements);
	const bonesOf = (root) => { const out = []; root.traverse((n) => { if (n.isBone) out.push(arr(n.matrixWorld)); }); return out; };
	const rigs = window.__cozyclay.rigs ?? {};
	const idOf = (rig) => Object.keys(rigs).find((k) => rigs[k] === rig) ?? null;
	const g = window.__cozyclayGhosts, p = window.__cozyclayPhysics, d = window.__cozyclayDraftGhost;
	if (g) g.scene.updateMatrixWorld(true);
	const ghosts = g ? { shown: g.set.object.visible && !!g.set.object.parent, active: idOf(g.set.rig), entries: g.entries,
		slots: g.set.slots.map((s) => ({ visible: s.rig.visible, f: s.f, order: s.order, color: s.material.color.toArray(), opacity: s.material.opacity, bones: s.rig.visible ? bonesOf(s.rig) : null, records: s.records.map((r) => ({ id: r.id, visible: r.group.visible })) })) } : null;
	const physics = p ? { visible: p.overlay.object.visible && !!p.overlay.object.parent, drawn: JSON.parse(JSON.stringify(p.overlay.last ?? null)) } : null;
	const draft = d ? { on: d.on, state: d.state, draft: d.draft ? { n: d.draft.n, at: d.draft.at, characterId: d.draft.characterId, installed: d.draft.installed, ended: d.draft.ended ?? null, qa: d.draft.qa, frames: d.draft.frames } : null,
		slot: d.set.slots[0] ? { visible: d.set.slots[0].rig.visible, f: d.set.slots[0].f, color: d.set.slots[0].material.color.toArray(), opacity: d.set.slots[0].material.opacity, bones: d.on ? bonesOf(d.set.slots[0].rig) : null } : null,
		label: { visible: d.label.visible, position: d.label.position.toArray(), opacity: d.label.material.opacity, scale: d.label.scale.toArray(), text: d.label.userData.text } } : null;
	return { now: Date.now(), ghosts, physics, draft, motion: window.__cozyclay.motion ? { frameCount: window.__cozyclay.motion.frameCount, fps: window.__cozyclay.motion.fps } : null };
})()`;

async function record(dir, show) {
	await settle(cdp, 4);
	const setup = await cdp.evaluate(SETUP), state = await cdp.evaluate(STATE), draw = await cdp.evaluate(DRAW), overlay = await cdp.evaluate(OVERLAY);
	const name = show.replace(/[^a-z0-9.-]/gi, "_");
	writeFileSync(join(dir, `${name}.json`), JSON.stringify({ show, look, setup, state, draw, overlay }));
	const pane = await cdp.evaluate(`(() => { const p = window.__cozyclay.mainPane; if (!p) return null; const b = p.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()`);
	if (pane && pane[2] > 0 && pane[3] > 0) {
		const shot = await cdp.send("Page.captureScreenshot", { format: "png", clip: { x: pane[0], y: pane[1], width: pane[2], height: pane[3], scale: 1 } });
		writeFileSync(join(dir, `${name}.png`), Buffer.from(shot.data, "base64"));
	}
	return { show, items: draw.items?.length ?? 0, ghosts: overlay.ghosts?.slots?.filter((s) => s.visible).length ?? 0, physics: Boolean(overlay.physics?.drawn), draft: Boolean(overlay.draft?.on) };
}

const ghostsOff = `import("/src/view-ghosts.js").then((m) => m.setGhostSettings({ mode: "off" }))`;
const physicsOff = `import("/src/physics-overlay-settings.js").then((m) => m.setPhysicsOverlay({ all: false }))`;
const at = async (q) => { const n = await cdp.evaluate("window.__cozyclay.frameCount"); const f = Math.max(0, Math.round((n - 1) * q)); await cdp.evaluate(`window.__cozyclay.scrub(${f})`); await settle(cdp, 3); return f; };

const log = [];
for (const d of chosen) {
	const dir = join(outDir, d.id);
	if (existsSync(join(dir, "done.json"))) continue;
	mkdirSync(dir, { recursive: true });
	const shows = [];
	try {
		await open(cdp, studioUrl, d.file);
		await cdp.evaluate(ghostsOff); await cdp.evaluate(physicsOff);
		if (framed) {
			const id = await cdp.evaluate("(() => { const c = window.__cozyclay; const rigs = c.rigs ?? {}; return Object.keys(rigs).find((k) => rigs[k] === c.rigA) ?? (c.characters ?? [])[0]?.id ?? null; })()");
			const clicked = await cdp.evaluate(`(() => { const e = document.querySelector('[role=treeitem][data-node-id=' + JSON.stringify(${JSON.stringify("character:")} + ${JSON.stringify(id)}) + '] button.hierarchy-row'); if (!e) return false; e.click(); return true; })()`);
			if (clicked) {
				await sleep(300);
				for (const [code, key] of [["KeyF", "f"], ["Escape", "Escape"]]) {
					await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code, key, windowsVirtualKeyCode: code === "KeyF" ? 70 : 27 });
					await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code, key, windowsVirtualKeyCode: code === "KeyF" ? 70 : 27 });
					await sleep(code === "KeyF" ? 1500 : 300);
				}
			}
		}
		if (wanted.includes("rest")) { await at(0.5); shows.push(await record(dir, "rest")); }
		for (const [show, settings, q] of [["ghosts-step", { mode: "step", count: 3, step: 4 }, 0.5], ["ghosts-dense", { mode: "step", count: 6, step: 1 }, 0.1], ["ghosts-keys", { mode: "keys", count: 3 }, 0.5]]) {
			if (!wanted.includes(show)) continue;
			await cdp.evaluate(`import("/src/view-ghosts.js").then((m) => m.setGhostSettings(${JSON.stringify(settings)}))`);
			await at(q);
			shows.push(await record(dir, show));
			await cdp.evaluate(ghostsOff);
		}
		for (const [show, q] of [["physics-a", 0.25], ["physics-b", 0.75]]) {
			if (!wanted.includes(show)) continue;
			await cdp.evaluate(`import("/src/physics-overlay-settings.js").then((m) => m.setPhysicsOverlay({ all: true }))`);
			await at(q);
			shows.push(await record(dir, show));
			await cdp.evaluate(physicsOff);
		}
		if (wanted.includes("draft")) {
			// the installed take of the active character as an agent's draft (not installed, QA with two problems)
			await at(0.5);
			// the page's clock stands still from here (the draft ghost's frame is read off it each drawn frame): the draw
			// and the hooks are read at one frame of the draft's loop
			await cdp.evaluate(`(() => { const t = Date.now(); window.__realNow ??= Date.now; Date.now = () => t; })()`);
			await cdp.evaluate(`(async () => {
				const m = await import("/src/agent-progress.js"), c = window.__cozyclay;
				const rigs = c.rigs ?? {}, active = window.__cozyclayGhosts?.set?.rig, id = Object.keys(rigs).find((k) => rigs[k] === c.rigA) ?? Object.keys(rigs)[0];
				m.publishDraft(id, { take: c.motion, installed: false, qa: { total: 2, groups: [] }, label: "draft" });
			})()`);
			await cdp.evaluate(`(() => { const t = Date.now(); Date.now = () => t + 458; })()`);
			await sleep(400);
			shows.push(await record(dir, "draft"));
			await cdp.evaluate(`(() => { if (window.__realNow) Date.now = window.__realNow; })()`);
			await cdp.evaluate(`import("/src/agent-progress.js").then((m) => m.clearProgress())`);
		}
		writeFileSync(join(dir, "done.json"), JSON.stringify({ id: d.id, look, shows, stalls: cdp.stalls ?? 0 }));
		log.push({ id: d.id, ok: true, shows: shows.length });
		console.log(d.id, shows.map((s) => `${s.show}:${s.items}/${s.ghosts}/${s.physics ? "p" : "-"}/${s.draft ? "d" : "-"}`).join(" "));
	} catch (e) {
		log.push({ id: d.id, ok: false, error: String(e?.message ?? e).slice(0, 200) });
		console.log(d.id, "failed", String(e?.message ?? e).slice(0, 200));
	}
}
writeFileSync(join(outDir, `log-${Date.now()}.json`), JSON.stringify(log, null, 1));
stop();
process.exit(0);
