#!/usr/bin/env node
// The stage furniture's interaction reference (lane bind-furniture-stage): presses and drags on a route's marks and
// line and on a crane's marks in the JS viewport of this tree, in a headless Chrome, with the page's answers.
//
//   node stage-record.mjs <docs dir> <furniture plan.json> <out dir> [--port 5870] [--cdp 5871]
//
// For each planned document with a route or a rail shot, each gesture is a case on a freshly opened page:
//   route-drag-end     the routed object's row selected, its last mark pressed and dragged 60 px right, released
//   route-slide        the same object, its first mark Shift-dragged 50 px down, released
//   route-add-delete   a double-click on the route's middle (a mark is added and selected), then Delete
//   crane-drag         the playhead on the rail shot, its first crane mark dragged 50 px up, released
//   crane-slide        the same shot, its last crane mark Shift-dragged 50 px left, released
// The marks and the line are found on screen from the page's own drawn nodes (owner marks pathIndex, craneIndex)
// through the editor camera, only where the canvas is on top (a panel over the pane takes a press in the page); a
// case with no such mark is skipped (logged). Each case is <out>/<doc>/<case>.json { setup, start, steps: [{ input, state }] },
// `input` in the screen oracle's event shape (oracle.mjs), `state` page.js STATE (cameras, selection, path mark,
// history, document).
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { SETUP, STATE } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, planFile, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5870)), cdpPort = Number(opt("--cdp", 5871));
if (!docsDir || !planFile || !outDir) { console.error("usage: node stage-record.mjs <docs dir> <plan.json> <out dir> [--port] [--cdp]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;
const plan = JSON.parse(readFileSync(planFile, "utf8")).filter((d) => d.features.includes("route") || d.features.includes("rail"));

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

const scenesOf = (doc) => (doc.scenes ?? doc.scenesDocument)?.scenes ?? [];
const MOD = { shift: 8 };

/** The drawn marks of `key` (the 0.085 m dots) in window pixels, through the editor camera. */
const dotsOf = (key) => cdp.evaluate(`(() => { const c = window.__cozyclay, cam = c.editorCam, b = c.mainPane.getBoundingClientRect(), out = [];
	cam.updateMatrixWorld();
	cam.parent.traverse((n) => { if (!n.isMesh || n.userData?.[${JSON.stringify(key)}] === undefined || n.geometry?.parameters?.radius !== 0.085) return;
		const p = new n.position.constructor(); n.getWorldPosition(p); p.project(cam);
		const x = b.left + ((p.x + 1) / 2) * b.width, y = b.top + ((1 - p.y) / 2) * b.height;
		// only where the canvas itself is on top (a panel over the pane takes the press in the page)
		if (p.z <= 1 && document.elementFromPoint(Math.round(x), Math.round(y))?.tagName === "CANVAS") out.push({ i: n.userData[${JSON.stringify(key)}], x, y }); });
	return out.sort((a, b) => a.i - b.i); })()`);

/** The route's middle (object-path.js pathPointAtFraction(path, 0.5)) in window pixels. */
const routeMiddle = (path) => cdp.evaluate(`import("/src/object-path.js").then((m) => { const c = window.__cozyclay, cam = c.editorCam, b = c.mainPane.getBoundingClientRect();
	const at = m.pathPointAtFraction(${JSON.stringify(path)}, 0.5); if (!at) return null; const p = new cam.position.constructor(at.x, at.y + 0.02, at.z); cam.updateMatrixWorld(); p.project(cam);
	const x = b.left + ((p.x + 1) / 2) * b.width, y = b.top + ((1 - p.y) / 2) * b.height;
	return p.z <= 1 && document.elementFromPoint(Math.round(x), Math.round(y))?.tagName === "CANVAS" ? { x, y } : null; })`);

async function selectRow(id) {
	const find = `(() => { const e = document.querySelector('[role=treeitem][data-node-id=' + JSON.stringify(${JSON.stringify("object:" + id)}) + '] button.hierarchy-row'); if (!e) return false; e.click(); return true; })()`;
	let at = await cdp.evaluate(find);
	if (!at) {
		await cdp.evaluate(`(() => { for (const e of document.querySelectorAll('[role=treeitem][aria-expanded=false]')) e.querySelector(':scope > button.hierarchy-toggle')?.click(); })()`);
		await sleep(200);
		at = await cdp.evaluate(find);
	}
	await settle(cdp, 4);
	return at;
}

async function send(steps, input) {
	if (input.type === "mouse") await cdp.send("Input.dispatchMouseEvent", { type: input.kind, x: input.x, y: input.y, button: input.button, buttons: input.buttons, clickCount: input.clickCount ?? 1, modifiers: input.modifiers ?? 0 });
	else await cdp.send("Input.dispatchKeyEvent", { type: input.kind, code: input.code, key: input.key, windowsVirtualKeyCode: input.vk, modifiers: input.modifiers ?? 0 });
	await settle(cdp, 3);
	steps.push({ input, state: await cdp.evaluate(STATE) });
}

const press = (x, y, modifiers = 0, clickCount = 1) => ({ type: "mouse", kind: "mousePressed", x, y, button: "left", buttons: 1, clickCount, modifiers });
const move = (x, y, modifiers = 0) => ({ type: "mouse", kind: "mouseMoved", x, y, button: "left", buttons: 1, modifiers });
const release = (x, y, modifiers = 0, clickCount = 1) => ({ type: "mouse", kind: "mouseReleased", x, y, button: "left", buttons: 0, clickCount, modifiers });

async function drag(steps, from, dx, dy, modifiers = 0) {
	await send(steps, press(from.x, from.y, modifiers));
	for (const f of [1 / 3, 2 / 3, 1]) await send(steps, move(Math.round(from.x + dx * f), Math.round(from.y + dy * f), modifiers));
	await send(steps, release(Math.round(from.x + dx), Math.round(from.y + dy), modifiers));
}

const log = [];
for (const d of plan) {
	const file = join(docsDir, `${d.id}.json`);
	if (!existsSync(file)) { log.push({ id: d.id, missing: "document" }); continue; }
	const doc = JSON.parse(readFileSync(file, "utf8"));
	const scene = scenesOf(doc)[0] ?? {};
	const routed = (scene.objects ?? []).find((o) => o.path && !o.attach);
	const railShot = (scene.shotDocument?.shots ?? []).find((s) => s.camera?.cameraRail);
	const cases = [];
	if (routed) cases.push("route-drag-end", "route-slide", "route-add-delete");
	if (railShot) cases.push("crane-drag", "crane-slide");
	mkdirSync(join(outDir, d.id), { recursive: true });
	for (const name of cases) {
		const outFile = join(outDir, d.id, `${name}.json`);
		if (existsSync(outFile)) continue;
		try {
			await open(cdp, studioUrl, file);
			await cdp.evaluate(`window.__cozyclay.scrub(${name.startsWith("crane") ? railShot.startFrame ?? 0 : 0})`);
			await settle(cdp, 4);
			if (name.startsWith("route") && !(await selectRow(routed.id))) { log.push({ id: d.id, name, missing: "tree item" }); continue; }
			await sleep(300);
			const setup = await cdp.evaluate(SETUP), start = await cdp.evaluate(STATE), steps = [];
			const dots = await dotsOf(name.startsWith("route") ? "pathIndex" : "craneIndex");
			if (!dots.length) { log.push({ id: d.id, name, missing: "marks on screen" }); continue; }
			if (name === "route-drag-end") await drag(steps, dots.at(-1), 60, 0);
			else if (name === "route-slide") await drag(steps, dots[0], 0, 50, MOD.shift);
			else if (name === "crane-drag") await drag(steps, dots[0], 0, -50);
			else if (name === "crane-slide") await drag(steps, dots.at(-1), -50, 0, MOD.shift);
			else if (name === "route-add-delete") {
				const path = start.doc.scene.objects.find((o) => o.id === routed.id)?.path;
				const mid = path && (await routeMiddle(path));
				if (!mid) { log.push({ id: d.id, name, missing: "route middle" }); continue; }
				const [x, y] = [Math.round(mid.x), Math.round(mid.y)];
				await send(steps, press(x, y, 0, 1));
				await send(steps, release(x, y, 0, 1));
				await send(steps, press(x, y, 0, 2));
				await send(steps, release(x, y, 0, 2));
				await send(steps, { type: "key", kind: "rawKeyDown", code: "Delete", key: "Delete", vk: 46 });
				await send(steps, { type: "key", kind: "keyUp", code: "Delete", key: "Delete", vk: 46 });
			}
			writeFileSync(outFile, JSON.stringify({ id: d.id, name, routed: routed?.id ?? null, setup, start, steps }));
			log.push({ id: d.id, name, ok: true, steps: steps.length });
			console.log(d.id, name, steps.length, "steps");
		} catch (e) {
			log.push({ id: d.id, name, ok: false, error: String(e?.message ?? e).slice(0, 200) });
			console.log(d.id, name, "failed", String(e?.message ?? e).slice(0, 200));
		}
	}
}
writeFileSync(join(outDir, `log-${Date.now()}.json`), JSON.stringify(log, null, 1));
stop();
process.exit(0);
