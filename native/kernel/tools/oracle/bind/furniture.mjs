#!/usr/bin/env node
// The bind lanes' reference for what the screen corpus has none of: the JS viewport's editor furniture, look-through
// and playback frames, recorded from this tree's Studio in a headless Chrome (PORT-BIND.md).
//
//   node furniture.mjs <docs dir> <out dir> [--port 5671] [--cdp 5672] [--count 48] [--only <doc id>]
//
// Documents are chosen by feature (routes, held objects, rail and crane shots, light objects, effects, text, then a
// seeded fill). For each document, each "show" is reached through the page's own QA hooks and tree items only:
//   rest           as opened, frame 0
//   select:<id>    the object's tree row clicked (its row button) (gizmo visuals and pick proxies, route and rail handles, held-object
//                  edit, light marks), up to three objects per document, kinds first
//   measure        the measure tool on (viewport-tools.js) and two presses on the pane
//   look-through   the shot camera looked through (letterbox, inset, shot ghost hidden)
//   frame:<n>      the playhead at 25, 50 and 75 % of the timeline (what playback shows at those frames)
// and written as <out>/<doc>/<show>.json { setup, state, draw } (page.js readers: cameras, selection, handles,
// document, every drawn node with its owner marks) and <out>/<doc>/<show>.png (the main pane, top row first).
// Furniture items are the draw's nodes whose owner marks name a handle, ring, marker, proxy or the shot camera.
import { mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { SETUP, STATE, DRAW } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5671)), cdpPort = Number(opt("--cdp", 5672)), want = Number(opt("--count", 48));
const only = opt("--only", null);
if (!docsDir || !outDir) { console.error("usage: node furniture.mjs <docs dir> <out dir> [--port] [--cdp] [--count] [--only]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;

const hashOf = (t) => { let h = 2166136261; for (const ch of t) { h ^= ch.charCodeAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
const scenesOf = (doc) => (doc.scenes ?? doc.scenesDocument)?.scenes ?? [];

/** Features of a document (kinds only) and the objects worth selecting, rarest kind first. */
function survey(doc) {
	const f = new Set(), picks = [];
	for (const s of scenesOf(doc)) {
		for (const o of s.objects ?? []) {
			if (o.path) { f.add("route"); picks.push([0, o.id]); }
			if (o.attach) { f.add("held"); picks.push([1, o.id]); }
			if (o.renderer === "light") { f.add("light"); picks.push([2, o.id]); }
			if (o.renderer === "effect") { f.add("effect"); picks.push([3, o.id]); }
			if (o.renderer === "text") { f.add("text"); picks.push([4, o.id]); }
			if (o.renderer === "sculpt") picks.push([5, o.id]);
		}
		for (const sh of s.shotDocument?.shots ?? []) {
			if (sh.camera?.cameraRail) f.add("rail");
			if (sh.camera?.craneHeight != null) f.add("crane");
			if ((sh.cameraKeys ?? []).length > 1) f.add("moves");
		}
		if ((s.shotDocument?.waypoints ?? []).length) f.add("waypoints");
	}
	picks.sort((a, b) => a[0] - b[0]);
	const seen = new Set(), chosen = [];
	for (const [kind, id] of picks) { if (seen.has(kind) || chosen.length >= 3 || typeof id !== "string") continue; seen.add(kind); chosen.push(id); }
	return { features: [...f].sort(), picks: chosen };
}

const files = readdirSync(docsDir).filter((n) => /\.(json|cclayproject)$/.test(n) && !/requests|req-/.test(n)).sort();
const docs = [];
for (const n of files) {
	let doc; try { doc = JSON.parse(readFileSync(join(docsDir, n), "utf8")); } catch { continue; }
	docs.push({ id: basename(n).replace(/\.(json|cclayproject)$/, ""), file: join(docsDir, n), ...survey(doc) });
}
// every feature up to six documents, rarest first, then a seeded fill
const byFeature = new Map();
for (const d of docs) for (const k of d.features) byFeature.set(k, (byFeature.get(k) ?? 0) + 1);
const order = [...byFeature].sort((a, b) => a[1] - b[1]).map(([k]) => k);
const plan = [];
for (const k of order) for (const d of docs.filter((d) => d.features.includes(k)).sort((a, b) => hashOf(a.id) - hashOf(b.id))) {
	if (plan.filter((p) => p.features.includes(k)).length >= 6) break;
	if (!plan.includes(d)) plan.push(d);
}
for (const d of [...docs].sort((a, b) => hashOf(a.id) - hashOf(b.id))) { if (plan.length >= want) break; if (!plan.includes(d)) plan.push(d); }
const chosen = only ? docs.filter((d) => d.id === only) : plan.slice(0, want);
mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, "plan.json"), JSON.stringify(chosen.map(({ id, features, picks }) => ({ id, features, picks })), null, 1));

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

async function record(dir, show) {
	await settle(cdp, 4);
	const setup = await cdp.evaluate(SETUP), state = await cdp.evaluate(STATE), draw = await cdp.evaluate(DRAW);
	writeFileSync(join(dir, `${show.replace(/[^a-z0-9.-]/gi, "_")}.json`), JSON.stringify({ show, setup, state, draw }));
	const pane = await cdp.evaluate(`(() => { const p = window.__cozyclay.mainPane; if (!p) return null; const b = p.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()`);
	if (pane && pane[2] > 0 && pane[3] > 0) {
		const shot = await cdp.send("Page.captureScreenshot", { format: "png", clip: { x: pane[0], y: pane[1], width: pane[2], height: pane[3], scale: 1 } });
		writeFileSync(join(dir, `${show.replace(/[^a-z0-9.-]/gi, "_")}.png`), Buffer.from(shot.data, "base64"));
	}
	const owned = (draw.items ?? []).filter((it) => Object.keys(it.owner ?? {}).some((k) => k !== "sceneObjectId" && k !== "characterPick")).length;
	return { show, items: draw.items?.length ?? 0, furniture: owned };
}

const log = [];
for (const d of chosen) {
	const dir = join(outDir, d.id);
	if (existsSync(join(dir, "done.json"))) continue;
	mkdirSync(dir, { recursive: true });
	const shows = [];
	try {
		await open(cdp, studioUrl, d.file);
		await cdp.evaluate("window.__cozyclay.scrub(0)");
		shows.push(await record(dir, "rest"));
		for (const id of d.picks) {
			// the hierarchy names an object row `object:<id>`; a collapsed group ("props") is opened by its row's arrow key
			const find = `(() => { const e = document.querySelector('[role=treeitem][data-node-id=' + JSON.stringify(${JSON.stringify("object:" + id)}) + '] button.hierarchy-row'); if (!e) return false; e.click(); return true; })()`;
			let at = await cdp.evaluate(find);
			if (!at) {
				await cdp.evaluate(`(() => { for (const e of document.querySelectorAll('[role=treeitem][aria-expanded=false]')) e.querySelector(':scope > button.hierarchy-toggle')?.click(); })()`);
				await sleep(200);
				at = await cdp.evaluate(find);
			}
			if (!at) { shows.push({ show: `select:${id}`, missing: "tree item" }); continue; }
			await sleep(300);
			shows.push(await record(dir, `select:${id}`));
			await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code: "Escape", key: "Escape", windowsVirtualKeyCode: 27 });
			await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code: "Escape", key: "Escape", windowsVirtualKeyCode: 27 });
		}
		// the measure tool (viewport-tools.js, the same module instance the page runs): two presses on the pane
		await cdp.evaluate(`import("/src/viewport-tools.js").then((m) => m.setViewportTool("measure", true))`);
		await settle(cdp, 3);
		const pane = await cdp.evaluate(`(() => { const b = window.__cozyclay.mainPane.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()`);
		for (const [fx, fy] of [[0.4, 0.62], [0.6, 0.66]]) {
			const x = Math.round(pane[0] + pane[2] * fx), y = Math.round(pane[1] + pane[3] * fy);
			for (const type of ["mousePressed", "mouseReleased"]) await cdp.send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
			await settle(cdp, 2);
		}
		shows.push(await record(dir, "measure"));
		await cdp.evaluate(`import("/src/viewport-tools.js").then((m) => m.setViewportTool("measure", false))`);
		await cdp.evaluate("window.__cozyclay.setLookThrough(true)");
		await sleep(300);
		shows.push(await record(dir, "look-through"));
		await cdp.evaluate("window.__cozyclay.setLookThrough(false)");
		const n = await cdp.evaluate("window.__cozyclay.frameCount");
		for (const q of [0.25, 0.5, 0.75]) {
			const f = Math.max(0, Math.round((n - 1) * q));
			await cdp.evaluate(`window.__cozyclay.scrub(${f})`);
			shows.push(await record(dir, `frame:${f}`));
		}
		writeFileSync(join(dir, "done.json"), JSON.stringify({ id: d.id, features: d.features, shows, stalls: cdp.stalls ?? 0 }));
		log.push({ id: d.id, ok: true, shows: shows.length });
		console.log(d.id, d.features.join(","), shows.map((s) => `${s.show}:${s.furniture ?? s.missing}`).join(" "));
	} catch (e) {
		log.push({ id: d.id, ok: false, error: String(e?.message ?? e).slice(0, 200) });
		console.log(d.id, "failed", String(e?.message ?? e).slice(0, 200));
	}
}
writeFileSync(join(outDir, `log-${Date.now()}.json`), JSON.stringify(log, null, 1));
stop();
process.exit(0);
