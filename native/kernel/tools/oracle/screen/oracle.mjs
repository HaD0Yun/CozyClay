#!/usr/bin/env node
// The screen group's oracle: the JS original (the three.js viewport of this tree, in a headless Chrome) answering
// pointer and key gestures on recorded project documents.
//
//   node oracle.mjs record <projects dir> <cases dir> [--port 5675] [--cdp 5676] [--shard i/n] [--steps 16]
//     For each project: a seeded list of gestures from one general vocabulary (orbit, pan, look, dolly, pick, pick
//     empty floor, handle drag, keys, frame), each resolved against the page as it stands (where objects and handles
//     are on screen) into the concrete events it sends. Writes <cases dir>/<id>.json { id, project, seed, inputs }.
//   node oracle.mjs replay <projects dir> <cases dir> <out dir> [--port 5675] [--cdp 5676] [--shard i/n]
//     Sends each case's concrete events to a freshly opened page and writes what the page shows after each:
//     <out dir>/<id>.json { id, setup, start, draws, steps: [{ state, moves }] } (see page.js for the fields).
//
// The Rust port replays the same concrete events from the same start (setup, start.state) and must give the same
// states (compare.mjs). The dev server of this tree serves the page: run vite on --port first (PORT-screen.md).
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, basename } from "node:path";
import { launch, open, settle, sleep } from "./studio.mjs";
import { SETUP, STATE, CAMERA_ONLY, DRAW, SURVEY } from "./page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [command, projectsDir, casesDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5675)), cdpPort = Number(opt("--cdp", 5676)), steps = Number(opt("--steps", 16));
const [shard, shards] = (opt("--shard", "0/1")).split("/").map(Number);
const only = opt("--only", null);
const studioUrl = `http://127.0.0.1:${port}/app/`;
if (!["record", "replay"].includes(command) || !projectsDir || !casesDir || (command === "replay" && !outDir)) {
	console.error("usage: node oracle.mjs record <projects> <cases> | replay <projects> <cases> <out>  [--port] [--cdp] [--shard i/n] [--only id]");
	process.exit(2);
}

// ---- seeded choice: mulberry32 over a string hash ----
const hashOf = (text) => { let h = 2166136261; for (const ch of text) { h ^= ch.charCodeAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
const rng = (seed) => { let a = seed >>> 0; return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
const pick = (r, list) => list[Math.floor(r() * list.length)];
const between = (r, lo, hi) => Math.round(lo + r() * (hi - lo));

// ---- concrete events (CDP Input.*) ----
const BUTTONS = { left: 1, right: 2, middle: 4 };
const MOD = { alt: 1, ctrl: 2, meta: 4, shift: 8 };
const KEYS = {
	KeyW: { key: "w", vk: 87 }, KeyE: { key: "e", vk: 69 }, KeyR: { key: "r", vk: 82 }, KeyF: { key: "f", vk: 70 }, KeyZ: { key: "z", vk: 90 }, KeyD: { key: "d", vk: 68 },
	Home: { key: "Home", vk: 36 }, End: { key: "End", vk: 35 }, Escape: { key: "Escape", vk: 27 }, Delete: { key: "Delete", vk: 46 },
};
function dragEvents(button, from, delta, moves, modifiers = 0) {
	const ev = [{ type: "mouseMoved", x: from[0], y: from[1], button: "none", buttons: 0, modifiers }, { type: "mousePressed", x: from[0], y: from[1], button, buttons: BUTTONS[button], clickCount: 1, modifiers }];
	for (let k = 1; k <= moves; k++) ev.push({ type: "mouseMoved", x: Math.round(from[0] + (delta[0] * k) / moves), y: Math.round(from[1] + (delta[1] * k) / moves), button, buttons: BUTTONS[button], modifiers });
	const end = ev[ev.length - 1];
	ev.push({ type: "mouseReleased", x: end.x, y: end.y, button, buttons: 0, clickCount: 1, modifiers });
	return ev;
}
const clickEvents = (at, modifiers = 0) => dragEvents("left", at, [0, 0], 0, modifiers);
const keyEvents = (code, modifiers = 0) => {
	const k = KEYS[code];
	return [{ type: "rawKeyDown", code, key: k.key, windowsVirtualKeyCode: k.vk, modifiers }, { type: "keyUp", code, key: k.key, windowsVirtualKeyCode: k.vk, modifiers }];
};

async function send(cdp, event) {
	if (event.type === "frame") return cdp.evaluate(`window.__cozyclay.scrub(${event.frame})`);
	if (event.type === "mouseWheel") return cdp.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: event.x, y: event.y, deltaX: 0, deltaY: event.deltaY, modifiers: event.modifiers ?? 0 });
	if (event.type.startsWith("mouse")) return cdp.send("Input.dispatchMouseEvent", { type: event.type, x: event.x, y: event.y, button: event.button, buttons: event.buttons, clickCount: event.clickCount ?? 0, modifiers: event.modifiers ?? 0 });
	return cdp.send("Input.dispatchKeyEvent", { type: event.type, code: event.code, key: event.key, windowsVirtualKeyCode: event.windowsVirtualKeyCode, nativeVirtualKeyCode: event.windowsVirtualKeyCode, modifiers: event.modifiers ?? 0 });
}

/** Wait until the editor camera holds still for 5 frames (a glide has ended), at most 5 s. */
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

/** A gesture of the vocabulary, made concrete against the page as it stands now. */
async function resolve(cdp, r, setup) {
	const survey = await cdp.evaluate(SURVEY(32, 18));
	const free = survey.points;
	if (!free.length) return { gesture: { kind: "none" }, events: [] };
	const onObject = free.filter(p => p.id), empty = free.filter(p => !p.id), ids = [...new Set(onObject.map(p => p.id))];
	const handles = survey.handles.length ? survey.handles : survey.charHandles;
	const table = [["orbit", 2], ["pan", 1], ["look", 1], ["dolly", 2], ["pick", 3], ["pickEmpty", 1], ["handle", handles.length ? 4 : 0], ["key", 2], ["frame", 1]];
	const total = table.reduce((n, [, w]) => n + w, 0);
	let roll = r() * total, kind = "orbit";
	for (const [name, w] of table) { if (roll < w) { kind = name; break; } roll -= w; }
	const at = (p) => [p.x, p.y];
	switch (kind) {
		case "orbit": { const from = pick(r, free); const delta = [between(r, -240, 240), between(r, -120, 120)]; return { gesture: { kind, from: at(from), delta }, events: dragEvents("left", at(from), delta, 6, MOD.alt) }; }
		case "pan": { const from = pick(r, free); const delta = [between(r, -200, 200), between(r, -150, 150)]; return { gesture: { kind, from: at(from), delta }, events: dragEvents("middle", at(from), delta, 6) }; }
		case "look": { const from = pick(r, free); const delta = [between(r, -200, 200), between(r, -120, 120)]; return { gesture: { kind, from: at(from), delta }, events: dragEvents("right", at(from), delta, 6) }; }
		case "dolly": { const p = pick(r, free); const deltaY = pick(r, [-400, -120, 120, 400]); return { gesture: { kind, at: at(p), deltaY }, events: [{ type: "mouseMoved", x: p.x, y: p.y, button: "none", buttons: 0 }, { type: "mouseWheel", x: p.x, y: p.y, deltaY }] }; }
		case "pick": {
			if (!ids.length) return resolve(cdp, r, setup);
			const id = pick(r, ids), points = onObject.filter(p => p.id === id), p = points[Math.floor(points.length / 2)];
			return { gesture: { kind, id, at: at(p) }, events: clickEvents(at(p)) };
		}
		case "pickEmpty": { if (!empty.length) return resolve(cdp, r, setup); const p = pick(r, empty); return { gesture: { kind, at: at(p) }, events: clickEvents(at(p)) }; }
		case "handle": {
			const h = pick(r, handles), from = [Math.round(h.x), Math.round(h.y)], delta = [between(r, -120, 120), between(r, -90, 90)];
			return { gesture: { kind, axis: h.axis, character: !survey.handles.length, from, delta }, events: dragEvents("left", from, delta, 6) };
		}
		case "key": {
			const [code, mods] = pick(r, [["KeyW", 0], ["KeyE", 0], ["KeyR", 0], ["Home", 0], ["KeyF", 0], ["Escape", 0], ["End", 0], ["Delete", 0], ["KeyZ", MOD.ctrl], ["KeyZ", MOD.ctrl | MOD.shift], ["KeyD", MOD.ctrl]]);
			return { gesture: { kind, code, modifiers: mods }, events: keyEvents(code, mods) };
		}
		case "frame": { const frame = between(r, 0, Math.max(0, setup.frameCount - 1)); return { gesture: { kind, frame }, events: [{ type: "frame", frame }] }; }
	}
	return { gesture: { kind: "none" }, events: [] };
}

/** A step that does not end in 60 s fails its case (a page that stopped answering), not the whole run. */
const bounded = (promise, label) => Promise.race([promise, new Promise((_, no) => setTimeout(() => no(new Error(`${label}: no answer in 60 s`)), 60000).unref())]);

/** Run one step's events; the editor camera after each move inside a drag; the state when it has settled. */
async function play(cdp, events) {
	const moves = [];
	let pressed = false;
	for (const event of events) {
		if (process.env.SCREEN_ORACLE_TRACE) console.error("  send", JSON.stringify(event));
		await send(cdp, event);
		if (event.type === "mousePressed") pressed = true;
		if (event.type === "mouseReleased") pressed = false;
		// the camera a user sees after the move: FlyControls turns the look at once but the camera's rotation in the
		// next drawn frame (useFrame), so the read waits two frames (read at once, it raced the frame: 16 of 87 cases
		// differed between two runs)
		if (event.type === "mouseMoved" && pressed) { await settle(cdp, 2); moves.push(await cdp.evaluate(CAMERA_ONLY)); }
	}
	if (process.env.SCREEN_ORACLE_TRACE) console.error("  settle");
	await settle(cdp, 3);
	if (process.env.SCREEN_ORACLE_TRACE) console.error("  still");
	await still(cdp);
	return moves;
}

/** The draws at the first, middle and last frame, then back to frame 0. */
async function draws(cdp, frameCount) {
	const frames = [...new Set([0, Math.floor((frameCount - 1) / 2), Math.max(0, frameCount - 1)])];
	const out = [];
	for (const frame of frames) {
		await send(cdp, { type: "frame", frame });
		await settle(cdp, 3);
		out.push(await cdp.evaluate(DRAW));
	}
	await send(cdp, { type: "frame", frame: 0 });
	await settle(cdp, 3);
	return out;
}

// state.doc only when it changed since the state before (else "same"): documents are the largest part
function thin(state, before) {
	const text = JSON.stringify(state.doc);
	if (before && before.docText === text) return { state: { ...state, doc: "same" }, docText: text };
	return { state, docText: text };
}

async function main() {
	const files = readdirSync(projectsDir).filter(n => n.endsWith(".cclayproject")).sort().filter((_, i) => i % shards === shard).filter(n => !only || n.startsWith(only));
	mkdirSync(casesDir, { recursive: true });
	if (outDir) mkdirSync(outDir, { recursive: true });
	const log = [];
	{
		for (const name of files) {
			const id = basename(name, ".cclayproject"), t0 = Date.now();
			// a fresh browser per project: no storage, seed script or page state carried from the one before
			const children = [], cleanups = [];
			let cdp = null;
			try {
				cdp = await launch({ cdpPort, children, cleanups });
				await open(cdp, studioUrl, join(projectsDir, name));
				await still(cdp);
				const setup = await cdp.evaluate(SETUP);
				if (command === "record") {
					const seed = hashOf(id), r = rng(seed), inputs = [];
					for (let s = 0; s < steps; s++) {
						const step = await resolve(cdp, r, setup); if (process.env.SCREEN_ORACLE_TRACE) console.error("next", JSON.stringify(step.gesture));
						const ts = Date.now();
						await bounded(play(cdp, step.events), `${id} step ${s} ${step.gesture.kind}`);
						if (process.env.SCREEN_ORACLE_TRACE) console.error(`${id} ${s} ${JSON.stringify(step.gesture)} ${Date.now() - ts} ms ${await cdp.evaluate("document.visibilityState")}`);
						inputs.push(step);
					}
					writeFileSync(join(casesDir, `${id}.json`), JSON.stringify({ id, project: name, seed, setup, inputs }));
				} else {
					const kase = JSON.parse(readFileSync(join(casesDir, `${id}.json`), "utf8"));
					const start = await cdp.evaluate(STATE);
					const drawn = await draws(cdp, setup.frameCount);
					const out = { id, setup, start, draws: drawn, steps: [] };
					let before = { docText: JSON.stringify(start.doc) };
					for (const step of kase.inputs) {
						const moves = await bounded(play(cdp, step.events), `${id} ${step.gesture.kind}`);
						const t = thin(await cdp.evaluate(STATE), before);
						before = t;
						const row = { gesture: step.gesture, state: t.state, moves };
						if (step.gesture.kind === "frame") row.draw = await cdp.evaluate(DRAW);
						out.steps.push(row);
					}
					writeFileSync(join(outDir, `${id}.json`), JSON.stringify(out));
				}
				log.push({ id, ok: true, ms: Date.now() - t0 });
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
	}
	const target = command === "record" ? casesDir : outDir;
	writeFileSync(join(target, `log-${shard}-of-${shards}.json`), JSON.stringify(log, null, 1));
	console.log(JSON.stringify({ command, shard: `${shard}/${shards}`, cases: log.length, ok: log.filter(l => l.ok).length, ms: log.reduce((n, l) => n + l.ms, 0) }));
}
await main();
