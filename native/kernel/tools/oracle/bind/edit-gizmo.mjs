#!/usr/bin/env node
// Widens the bind corpus for the object gizmo (lane bind-furniture-edit): furniture.mjs records the gizmo in its
// default tool only (move, nothing hovered or held). This records, per selected object of the furniture plan, each
// tool (W move, E rotate, R scale) as it stands, then the pointer over one of its handles (hover) and pressed on it
// (the held highlight), from this tree's Studio in a headless Chrome, as furniture.mjs does.
//
//   node edit-gizmo.mjs <docs dir> <furniture corpus> <out dir> [--port 5865] [--cdp 5866] [--only <doc id>]
//
// Each show is <out>/<doc>/<show>.json { show, setup, before, inputs, state, draw }: `before` is the page's state
// before the show's pointer inputs (window pixels, CDP mouse events) and `state` / `draw` after them, so a port
// seeds `before` and replays `inputs`. Shows: `<tool>:<id>`, `<tool>-hover:<id>`, `<tool>-press:<id>`.
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { SETUP, STATE, DRAW } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, furnitureDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5865)), cdpPort = Number(opt("--cdp", 5866));
const only = opt("--only", null);
if (!docsDir || !furnitureDir || !outDir) { console.error("usage: node edit-gizmo.mjs <docs dir> <furniture corpus> <out dir> [--port] [--cdp] [--only]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;

const plan = JSON.parse(readFileSync(join(furnitureDir, "plan.json"), "utf8")).filter((d) => existsSync(join(furnitureDir, d.id, "done.json")) && (!only || d.id === only));
mkdirSync(outDir, { recursive: true });

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

const key = async (code, k, vk) => {
	await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code, key: k, windowsVirtualKeyCode: vk });
	await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code, key: k, windowsVirtualKeyCode: vk });
};
const mouse = (type, x, y, buttons = 0) => cdp.send("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: type === "mouseMoved" ? 0 : 1 });

async function record(dir, show, before, inputs) {
	await settle(cdp, 4);
	const setup = await cdp.evaluate(SETUP), state = await cdp.evaluate(STATE), draw = await cdp.evaluate(DRAW);
	writeFileSync(join(dir, `${show.replace(/[^a-z0-9.-]/gi, "_")}.json`), JSON.stringify({ show, setup, before, inputs, state, draw }));
	return show;
}

/**
 * A point where the gizmo takes the pointer (the canvas cursor turns "grab", object-gizmo.jsx onHover): each
 * on-canvas handle point (`__gizmoHandles`, planes and axes first), then rays out of the gizmo's centre in eight
 * directions, 3 px apart, up to 180 px (a rotate gizmo reports its rings at the centre).
 */
async function handleOf() {
	const list = await cdp.evaluate(`(() => { const c = document.querySelector("canvas[data-engine]"); return (window.__gizmoHandles?.() ?? []).filter(h => document.elementFromPoint(Math.round(h.x), Math.round(h.y)) === c).map(h => ({ axis: h.axis, x: Math.round(h.x), y: Math.round(h.y) })).sort((a, b) => a.axis < b.axis ? -1 : 1); })()`);
	if (!list.length) return null;
	const grab = async (x, y) => {
		await mouse("mouseMoved", x, y);
		await settle(cdp, 1);
		return (await cdp.evaluate(`document.querySelector("canvas[data-engine]").style.cursor`)) === "grab";
	};
	for (const h of [...list.filter((h) => h.axis !== "screen" && h.axis !== "centre"), ...list.filter((h) => h.axis === "screen" || h.axis === "centre")]) if (await grab(h.x, h.y)) return h;
	const c = list[0];
	for (let r = 3; r <= 180; r += 3) for (let k = 0; k < 8; k++) {
		const x = Math.round(c.x + r * Math.cos((k * Math.PI) / 4)), y = Math.round(c.y + r * Math.sin((k * Math.PI) / 4));
		if (await grab(x, y)) return { axis: "ring", x, y };
	}
	return null;
}

for (const d of plan) {
	const dir = join(outDir, d.id);
	if (existsSync(join(dir, "done.json"))) continue;
	mkdirSync(dir, { recursive: true });
	const shows = [];
	try {
		await open(cdp, studioUrl, join(docsDir, `${d.id}.json`));
		await cdp.evaluate("window.__cozyclay.scrub(0)");
		for (const id of d.picks) {
			const find = `(() => { const e = document.querySelector('[role=treeitem][data-node-id=' + JSON.stringify(${JSON.stringify("object:" + id)}) + '] button.hierarchy-row'); if (!e) return false; e.click(); return true; })()`;
			let at = await cdp.evaluate(find);
			if (!at) {
				await cdp.evaluate(`(() => { for (const e of document.querySelectorAll('[role=treeitem][aria-expanded=false]')) e.querySelector(':scope > button.hierarchy-toggle')?.click(); })()`);
				await sleep(200);
				at = await cdp.evaluate(find);
			}
			if (!at) { shows.push(`select:${id} missing`); continue; }
			await sleep(300);
			for (const [tool, code, k, vk] of [["move", "KeyW", "w", 87], ["rotate", "KeyE", "e", 69], ["scale", "KeyR", "r", 82]]) {
				await key(code, k, vk);
				await sleep(150);
				shows.push(await record(dir, `${tool}:${id}`, null, []));
				const h = await handleOf();
				await mouse("mouseMoved", 2, 2);
				if (!h) continue;
				await settle(cdp, 2);
				const before = await cdp.evaluate(STATE);
				await mouse("mouseMoved", h.x, h.y);
				shows.push(await record(dir, `${tool}-hover:${id}`, before, [{ type: "mouseMoved", x: h.x, y: h.y, axis: h.axis }]));
				await mouse("mousePressed", h.x, h.y, 1);
				shows.push(await record(dir, `${tool}-press:${id}`, before, [{ type: "mouseMoved", x: h.x, y: h.y, axis: h.axis }, { type: "mousePressed", x: h.x, y: h.y }]));
				await mouse("mouseReleased", h.x, h.y, 0);
				// move the pointer off the canvas handles before the next tool (a corner of the pane)
				await mouse("mouseMoved", 2, 2);
				await settle(cdp, 2);
			}
			await key("KeyW", "w", 87);
			await key("Escape", "Escape", 27);
			await sleep(150);
		}
		writeFileSync(join(dir, "done.json"), JSON.stringify({ id: d.id, shows, stalls: cdp.stalls ?? 0 }));
		console.log(d.id, shows.length, "shows");
	} catch (e) {
		console.log(d.id, "failed", String(e?.message ?? e).slice(0, 200));
	}
}
stop();
process.exit(0);
