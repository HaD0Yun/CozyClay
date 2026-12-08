#!/usr/bin/env node
// The pose group's oracle: the JS original (this tree's Studio page in an owned headless Chrome, served by the dev
// server with the trace wrappers of vite.trace.config.mjs) loading saved projects, playing them, and taking pose and
// IK edits: pointer drags of the IK handles at the ends and the middle of the take, keyed poses, range pins at the
// ends of ranges (world and object targets, limb and body reach), key moves and removals, timing edits, undo, redo.
//
//   node oracle.mjs <projects dir> <out dir> [--port 5680] [--cdp 5681] [--shard i/n] [--only id] [--no-trace] [--phase keys]
//
// --replay <run dir> sends a recorded run's sessions again (replaySession below): the measure of the JS against itself
// and the input of the port's replay.
// --no-dumps keeps the trace hook (sessions carry its solve log) and writes no dumps.
// --resume skips projects whose session file exists. Run it under `caffeinate -dims` on a Mac: a display that sleeps
// stops the page's frames (every page call has a 90 s bound, so a stalled page fails its session instead of hanging).
// --phase keys runs the Pose mode key bar instead (keysSession below): sessions/<id>.keys.json, raw/<id>.keys.jsonl.gz.
// --phase fixoff runs Fix mode off (fixoffSession): sessions/<id>.fixoff.json.
//
// Writes per project:
//   <out>/sessions/<id>.json   { id, setup, steps: [{ step, kind, args | events, receipt | error, state }] }
//     state = { doc (cast rows: pose, ikEdits, take edit and fixes), editor (camera, mode, focus, frame, handles,
//               pins, history), bones (world matrix of each bone of each cast rig), solves (the solver calls the
//               step's handle drags made, trace-hook.js LOG, when it made any) }
//   <out>/coverage/<id>.json   { url: [[function name, start offset, calls]] } for the src modules (V8 precise
//                              coverage, call counts), what the run reached
//   <out>/raw/<id>.<phase>.jsonl.gz the trace hook's dump for phase load | play | edit (keysload | keys): a line of call
//                              counts and caller edges, a line per sample, a line per binary (gzip)
// The gestures are drawn from a seeded generator (the project id), resolved against the page as it stands, and
// written as the concrete CDP events sent, so a replay (and the port) sends the same ones.
import { mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { join, basename, resolve as resolvePath } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { DOC, BONES, EDITOR, CONTROLS, CAMERA_NOW } from "./page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [projectsDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--") && !["--no-trace"].includes(argv[i - 1])));
const port = Number(opt("--port", 5680)), cdpPort = Number(opt("--cdp", 5681));
const [shard, shards] = opt("--shard", "0/1").split("/").map(Number);
const only = opt("--only", null), trace = !argv.includes("--no-trace"), phase = opt("--phase", "edit");
if (!projectsDir || !outDir) { console.error("usage: node oracle.mjs <projects dir> <out dir> [--port] [--cdp] [--shard i/n] [--only id] [--no-trace]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;
for (const d of ["sessions", "coverage", "raw"]) mkdirSync(join(outDir, d), { recursive: true });
const HOOK = readFileSync(new URL("./trace-hook.js", import.meta.url), "utf8");

// ---- seeded choice: mulberry32 over a string hash (as the screen oracle) ----
const hashOf = (text) => { let h = 2166136261; for (const ch of text) { h ^= ch.charCodeAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
const rng = (seed) => { let a = seed >>> 0; return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
const pick = (r, list) => list[Math.floor(r() * list.length)];
const between = (r, lo, hi) => Math.round(lo + r() * (hi - lo));

// ---- concrete events ----
const press = (x, y, modifiers = 0) => ({ type: "mousePressed", x: Math.round(x), y: Math.round(y), button: "left", buttons: 1, clickCount: 1, modifiers });
const move = (x, y, held, modifiers = 0) => ({ type: "mouseMoved", x: Math.round(x), y: Math.round(y), button: held ? "left" : "none", buttons: held ? 1 : 0, modifiers });
const release = (x, y, modifiers = 0) => ({ type: "mouseReleased", x: Math.round(x), y: Math.round(y), button: "left", buttons: 0, clickCount: 1, modifiers });
const clickEvents = (p) => [move(p.x, p.y, false), press(p.x, p.y), release(p.x, p.y)];
function dragEvents(from, delta, moves = 8) {
	const ev = [move(from.x, from.y, false), press(from.x, from.y)];
	for (let k = 1; k <= moves; k++) ev.push(move(from.x + (delta[0] * k) / moves, from.y + (delta[1] * k) / moves, true));
	const end = ev[ev.length - 1];
	ev.push(release(end.x, end.y));
	return ev;
}
const KEYS = { Digit1: { key: "1", vk: 49 }, Digit2: { key: "2", vk: 50 }, KeyZ: { key: "z", vk: 90 } };
const keyEvents = (code, modifiers = 0) => [{ type: "rawKeyDown", code, key: KEYS[code].key, windowsVirtualKeyCode: KEYS[code].vk, modifiers }, { type: "keyUp", code, key: KEYS[code].key, windowsVirtualKeyCode: KEYS[code].vk, modifiers }];
const UNDO_MOD = process.platform === "darwin" ? 4 : 2, SHIFT = 8;
async function sendEvent(cdp, e) {
	if (e.type.startsWith("mouse")) return cdp.send("Input.dispatchMouseEvent", { type: e.type, x: e.x, y: e.y, button: e.button, buttons: e.buttons, clickCount: e.clickCount ?? 0, modifiers: e.modifiers ?? 0 });
	return cdp.send("Input.dispatchKeyEvent", { type: e.type, code: e.code, key: e.key, windowsVirtualKeyCode: e.windowsVirtualKeyCode, nativeVirtualKeyCode: e.windowsVirtualKeyCode, modifiers: e.modifiers ?? 0 });
}
/** Until the view's camera holds still for 5 frames (a glide into Pose mode or onto a focus has ended), at most 5 s. */
async function still(cdp) {
	let last = null, same = 0;
	const deadline = Date.now() + 5000;
	while (Date.now() < deadline) {
		await settle(cdp, 1);
		const now = await cdp.evaluate(CAMERA_NOW);
		same = now === last ? same + 1 : 0;
		last = now;
		if (same >= 5) return true;
	}
	return false;
}
async function sendAll(cdp, events) {
	for (const e of events) {
		// a press starts where the camera has come to rest, so the same pixels pick the same thing on every run
		if (e.type === "mousePressed") await still(cdp);
		await sendEvent(cdp, e);
		if (e.type === "mouseMoved" && e.buttons) await settle(cdp, 1);
	}
	await settle(cdp, 3); await sleep(150); await still(cdp);
}

async function state(cdp) {
	const solves = await cdp.evaluate("globalThis.__poseSolveLog ? globalThis.__poseSolveLog() : null");
	return { doc: await cdp.evaluate(DOC), editor: await cdp.evaluate(EDITOR), bones: await cdp.evaluate(BONES), ...(solves?.length ? { solves } : {}) };
}
async function scrub(cdp, frame) { await cdp.evaluate(`window.__cozyclay.scrub(${frame})`); await settle(cdp, 4); await still(cdp); }
// an action, then the frames that show it (the rig is posed again on the next render)
const run = async (cdp, id, args) => { const receipt = await runNow(cdp, id, args); await settle(cdp, 4); await still(cdp); return receipt; };
const runNow = (cdp, id, args) => cdp.evaluate(`(async () => { try { const r = await window.__cozyclay.runStudioAction(${JSON.stringify(id)}, ${JSON.stringify(args)}); return { ok: r?.ok ?? true, code: r?.code ?? null, message: r?.message ?? null, output: r?.output ?? null }; } catch (e) { return { ok: false, code: e.code ?? e.name ?? null, message: String(e.message ?? e) }; } })()`);

const noDumps = argv.includes("--no-dumps");
async function dumpTraces(cdp, file) {
	if (!trace) return;
	// --no-dumps: the hook runs (the solve log is part of a session's state), its samples are dropped unwritten
	if (noDumps) { await cdp.evaluate("globalThis.__poseTraceDump ? (globalThis.__poseTraceDump(), 0) : 0"); return; }
	// one sample (and one binary) per evaluation: a page's dump can pass the length a string may have
	const n = await cdp.evaluate(`(() => { globalThis.__poseTraceHeld = globalThis.__poseTraceDump ? globalThis.__poseTraceDump() : { samples: [], counts: {}, bins: {} }; globalThis.__poseTraceBinIds = Object.keys(globalThis.__poseTraceHeld.bins); return [globalThis.__poseTraceHeld.samples.length, globalThis.__poseTraceBinIds.length]; })()`);
	const lines = [JSON.stringify({ counts: await cdp.evaluate("globalThis.__poseTraceHeld.counts"), edges: await cdp.evaluate("globalThis.__poseTraceHeld.edges") })];
	for (let i = 0; i < n[0]; i++) lines.push(await cdp.evaluate(`JSON.stringify({ sample: globalThis.__poseTraceHeld.samples[${i}] })`));
	for (let i = 0; i < n[1]; i++) lines.push(await cdp.evaluate(`(() => { const id = globalThis.__poseTraceBinIds[${i}]; return JSON.stringify({ bin: id, ...globalThis.__poseTraceHeld.bins[id] }); })()`));
	await cdp.evaluate("delete globalThis.__poseTraceHeld; delete globalThis.__poseTraceBinIds");
	writeFileSync(`${file}.gz`, gzipSync(Buffer.from(lines.join("\n") + "\n")));
}

async function coverage(cdp) {
	const { result } = await cdp.send("Profiler.takePreciseCoverage");
	const out = {};
	for (const s of result) {
		const m = /^https?:\/\/[^/]+\/src\/([^?]+)/.exec(s.url);
		if (!m) continue;
		out[m[1]] = s.functions.map(f => [f.functionName, f.ranges[0].startOffset, f.ranges[0].count]);
	}
	return out;
}
function mergeCoverage(into, part) {
	for (const [file, fns] of Object.entries(part)) {
		const have = into[file] ??= {};
		for (const [name, start, count] of fns) { const k = `${name}@${start}`; have[k] = (have[k] ?? 0) + count; }
	}
}

async function session(cdp, file) {
	const id = basename(file).replace(/\.cclayproject$/, "");
	const r = rng(hashOf(id));
	const steps = [], cov = {};
	const record = async (kind, body) => {
		const row = { step: steps.length, kind, ...body };
		try { row.state = await state(cdp); } catch (e) { row.stateError = String(e.message ?? e); }
		steps.push(row);
		return row;
	};
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	const project = await open(cdp, studioUrl, file);
	await still(cdp);
	const setup = await cdp.evaluate(`(() => { const c = window.__cozyclay; return { frameCount: c.frameCount, cast: (c.characters || []).map(e => ({ id: e.id, model: e.model, hidden: Boolean(e.hidden) })), rigs: Object.keys(c.rigs || {}), active: Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null }; })()`);
	await record("load", {});
	mergeCoverage(cov, await coverage(cdp));
	await dumpTraces(cdp, join(outDir, "raw", `${id}.load.jsonl`));

	// play: the ends, the quarters, then a second of playback
	const last = Math.max(0, (setup.frameCount ?? 1) - 1);
	for (const f of [0, Math.round(last / 4), Math.round(last / 2), Math.round((3 * last) / 4), last]) { await scrub(cdp, f); await record("scrub", { args: { frame: f } }); }
	await scrub(cdp, 0);
	await cdp.evaluate("window.__cozyclay.setPlaying(true)"); await sleep(1000); await cdp.evaluate("window.__cozyclay.setPlaying(false)"); await settle(cdp, 3);
	await record("play", { args: { ms: 1000 } });
	mergeCoverage(cov, await coverage(cdp));
	await dumpTraces(cdp, join(outDir, "raw", `${id}.play.jsonl`));

	// edits on the active character (a rig the editor can pose)
	const character = setup.active ?? setup.cast.find(c => !c.hidden)?.id ?? null;
	if (character) {
		const take = (await cdp.evaluate(DOC)).find(c => c.id === character);
		const frames = take?.takeFrames ?? setup.frameCount ?? 1, end = Math.max(0, Math.min(last, frames - 1)), mid = Math.round(end / 2);
		await sendAll(cdp, keyEvents("Digit2")); await sleep(400); await settle(cdp, 4);
		await record("enter", { events: keyEvents("Digit2") });
		// pointer drags of the handles at the ends and the middle
		for (const f of [0, end, mid]) {
			await scrub(cdp, f);
			for (let k = 0; k < 2; k++) {
				const { positions } = await cdp.evaluate(CONTROLS);
				const exposed = Object.entries(positions).filter(([, p]) => p.exposed).map(([t]) => t).sort();
				// no control to drag: the scrub is the step (a replay then stands on the same frame)
				if (!exposed.length) { await record("scrub", { args: { frame: f } }); break; }
				const track = pick(r, exposed);
				const focus = clickEvents(positions[track]);
				await sendAll(cdp, focus);
				const picks = (await cdp.evaluate(`window.__ikPickScreenPositions ? window.__ikPickScreenPositions().filter(p => p.trackId === ${JSON.stringify(track)} && p.part !== "hit-shaft" && p.part !== "hit-tip") : []`)) ?? [];
				const at = picks.length ? pick(r, picks) : positions[track];
				const angle = r() * Math.PI * 2, length = between(r, 20, 80);
				const drag = dragEvents(at, [Math.cos(angle) * length, Math.sin(angle) * length]);
				await sendAll(cdp, drag);
				// a second press on the control lets its focus go again (part of the step, so a replay sends it too)
				const unfocus = clickEvents((await cdp.evaluate(CONTROLS)).positions[track] ?? positions[track]);
				await sendAll(cdp, unfocus);
				await record("drag", { args: { frame: f, track, part: at.part ?? "control", axis: at.axis ?? null }, events: [...focus, ...drag, ...unfocus] });
			}
		}
		// keyed pose: the saved pose when the row has one, else the library's default, at the start and the end
		const bones = take?.pose?.bones ?? { lArm: [1.5632, 0.1164, -0.2889], rArm: [1.5632, -0.1164, 0.2889], lForeArm: [-0.0076, 0.0003, -0.0874], rForeArm: [-0.0076, -0.0003, 0.0874] };
		for (const f of [0, end]) { const args = { characterId: character, frame: f, pose: { bones } }; await record("action", { args: { id: "ik.applyPose", ...args }, receipt: await run(cdp, "ik.applyPose", args) }); }
		// range pins at the ends of ranges: limb and body reach, world and object targets, then one removed
		const tracks = ["leftHand", "rightHand", "leftFoot", "rightFoot"];
		const pinSpecs = [];
		const effector = async (track) => cdp.evaluate(`window.__cozyclay.rangePinEffector(${JSON.stringify(track)})`);
		const t1 = pick(r, tracks), t2 = pick(r, tracks.filter(t => t !== t1));
		await scrub(cdp, 0); await record("scrub", { args: { frame: 0 } });
		const p1 = await effector(t1);
		if (p1) pinSpecs.push({ id: "pin-a", track: t1, startFrame: 0, endFrame: Math.min(end, between(r, 4, 24)), blend: between(r, 1, 12), reach: "limb", target: { space: "world", position: [p1[0] + 0.05, p1[1], p1[2]] } });
		await scrub(cdp, end); await record("scrub", { args: { frame: end } });
		const p2 = await effector(t2);
		if (p2) pinSpecs.push({ id: "pin-b", track: t2, startFrame: Math.max(0, end - between(r, 4, 24)), endFrame: end, blend: between(r, 1, 12), reach: "body", target: { space: "world", position: [p2[0], p2[1] + 0.08, p2[2]] } });
		const objects = await cdp.evaluate("(window.__cozyclay.objects || []).filter(o => !o.hidden && o.kind !== 'light').map(o => o.id)");
		if (objects.length) pinSpecs.push({ id: "pin-c", track: t1, startFrame: mid, endFrame: Math.min(end, mid + between(r, 2, 12)), blend: between(r, 1, 6), target: { space: "object", objectId: pick(r, objects), local: [0, between(r, 0, 10) / 10, 0] } });
		pinSpecs.push({ id: "pin-bad", track: t1, startFrame: end, endFrame: end + 5, blend: 3, target: { space: "world", position: [0, 1, 0] } });
		for (const pin of pinSpecs) { const args = { characterId: character, pin, replaceExisting: true }; await record("action", { args: { id: "motion.rangePin.apply", ...args }, receipt: await run(cdp, "motion.rangePin.apply", args) }); }
		if (pinSpecs.length > 2) { const args = { characterId: character, pinId: pinSpecs[0].id }; await record("action", { args: { id: "motion.rangePin.remove", ...args }, receipt: await run(cdp, "motion.rangePin.remove", args) }); }
		// key moves and removals at the ends
		const keyed = ((await cdp.evaluate(DOC)).find(c => c.id === character)?.ikEdits?.keys ?? []).map(k => k.frame).sort((a, b) => a - b);
		if (keyed.length) {
			const from = keyed[keyed.length - 1], to = keyed.includes(end) ? Math.max(0, end - 1) : end;
			for (const [id, args] of [["ik.moveKey", { characterId: character, from, to }], ["ik.moveKey", { characterId: character, from: keyed[0], to: keyed[0] }], ["ik.removeKey", { characterId: character, frame: keyed[0] }]]) await record("action", { args: { id, ...args }, receipt: await run(cdp, id, args) });
		}
		// timing edits of the take
		if (take?.takeFrames) {
			const cut = Math.max(1, Math.round(end / 3));
			await record("action", { args: { id: "motion.cut", characterId: character, frame: cut }, receipt: await run(cdp, "motion.cut", { characterId: character, frame: cut }) });
			const receipt = steps[steps.length - 1].receipt, segs = receipt?.output?.segments ?? [];
			if (segs.length) { const args = { characterId: character, segmentId: segs[segs.length - 1].id, speed: pick(r, [0.5, 1.5, 2]) }; await record("action", { args: { id: "motion.setSegmentSpeed", ...args }, receipt: await run(cdp, "motion.setSegmentSpeed", args) }); }
			await record("action", { args: { id: "motion.trim", characterId: character, start: 0, end: Math.max(1, end - 2) }, receipt: await run(cdp, "motion.trim", { characterId: character, start: 0, end: Math.max(1, end - 2) }) });
		}
		// undo twice, redo once
		for (const [label, mods] of [["undo", UNDO_MOD], ["undo", UNDO_MOD], ["redo", UNDO_MOD | SHIFT]]) { const ev = keyEvents("KeyZ", mods); await sendAll(cdp, ev); await record(label, { events: ev }); }
		await scrub(cdp, mid); await record("scrub", { args: { frame: mid } });
		await sendAll(cdp, keyEvents("Digit1")); await record("leave", { events: keyEvents("Digit1") });
		mergeCoverage(cov, await coverage(cdp));
		await dumpTraces(cdp, join(outDir, "raw", `${id}.edit.jsonl`));
	}
	writeFileSync(join(outDir, "sessions", `${id}.json`), JSON.stringify({ id, setup, steps }));
	writeFileSync(join(outDir, "coverage", `${id}.json`), JSON.stringify(cov));
	return { id, steps: steps.length, character, stalls: cdp.stalls ?? 0 };
}

// The Pose mode key bar (shell/PoseKeyBar.jsx, a panel that stays; what its buttons run is this group's): K keys the
// whole body at the playhead, Shift+K removes a key, Breakdown keys a pose between two keys, Ghosts shows every
// keyed pose, Fill hands the keyed poses to MotionBricks (a model, not run: this dev server has no model route, so
// the action refuses after the hand-over, motion/pose-fill.js poseKeysSpec, has run).
async function keysSession(cdp, file) {
	const id = basename(file).replace(/\.cclayproject$/, "");
	const r = rng(hashOf(`${id}:keys`));
	const steps = [], cov = {};
	const record = async (kind, body) => {
		const row = { step: steps.length, kind, ...body };
		try { row.state = await state(cdp); row.state.ghosts = await cdp.evaluate("window.__cozyclayPoseGhosts ?? null"); row.state.status = await cdp.evaluate("document.querySelector('.pose-key-status')?.textContent ?? null"); } catch (e) { row.stateError = String(e.message ?? e); }
		steps.push(row);
		return row;
	};
	const click = async (selector) => {
		const at = await cdp.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(selector)}); if (!b || b.disabled) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
		if (!at) return null;
		const ev = clickEvents(at); await sendAll(cdp, ev); return ev;
	};
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	await open(cdp, studioUrl, file);
	await still(cdp);
	const setup = await cdp.evaluate(`(() => { const c = window.__cozyclay; return { frameCount: c.frameCount, cast: (c.characters || []).map(e => ({ id: e.id, model: e.model, hidden: Boolean(e.hidden) })), active: Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null }; })()`);
	await dumpTraces(cdp, join(outDir, "raw", `${id}.keysload.jsonl`));
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	const last = Math.max(0, (setup.frameCount ?? 1) - 1), mid = Math.round(last / 2), quarter = Math.round(last / 4);
	await sendAll(cdp, keyEvents("Digit2")); await sleep(400); await settle(cdp, 4);
	await record("enter", { events: keyEvents("Digit2") });
	const K = [{ type: "rawKeyDown", code: "KeyK", key: "k", windowsVirtualKeyCode: 75, modifiers: 0 }, { type: "keyUp", code: "KeyK", key: "k", windowsVirtualKeyCode: 75, modifiers: 0 }];
	const shiftK = K.map(e => ({ ...e, key: "K", modifiers: SHIFT }));
	for (const f of [0, mid, last]) { await scrub(cdp, f); await sendAll(cdp, K); await record("key", { args: { frame: f }, events: K }); }
	// a drag between keys, then K again there (a keyed pose that differs from the take)
	await scrub(cdp, quarter);
	const { positions } = await cdp.evaluate(CONTROLS);
	const exposed = Object.entries(positions).filter(([, p]) => p.exposed).map(([t]) => t).sort();
	if (exposed.length) {
		const track = pick(r, exposed), angle = r() * Math.PI * 2, length = between(r, 20, 60);
		const focus = clickEvents(positions[track]); await sendAll(cdp, focus);
		const drag = dragEvents(positions[track], [Math.cos(angle) * length, Math.sin(angle) * length]); await sendAll(cdp, drag);
		await sendAll(cdp, K);
		await record("drag-key", { args: { frame: quarter, track }, events: [...focus, ...drag, ...K] });
	}
	// a breakdown between the first two keys, at a seeded weight
	const at = Math.max(1, Math.round(quarter / 2));
	await scrub(cdp, at);
	const ev = await click('[data-testid="pose-breakdown"]');
	await record("breakdown", { args: { frame: at }, events: ev });
	// ghosts on, scrub, ghosts off
	const g1 = await click('[data-testid="pose-ghosts"]'); await scrub(cdp, mid); await record("ghosts", { args: { frame: mid }, events: g1 });
	const g2 = await click('[data-testid="pose-ghosts"]'); await record("ghosts", { events: g2 });
	// Shift+K on the middle key, then Fill (refused after the hand-over: no model route)
	await scrub(cdp, mid); await sendAll(cdp, shiftK); await record("unkey", { args: { frame: mid }, events: shiftK });
	const fill = await click('[data-fid="pose_fill"]');
	if (fill) { for (let i = 0; i < 40 && await cdp.evaluate("Boolean(document.querySelector('[data-fid=\"pose_fill\"]')?.disabled)"); i++) await sleep(250); }
	await record("fill", { events: fill });
	for (const [label, mods] of [["undo", UNDO_MOD], ["redo", UNDO_MOD | SHIFT]]) { const e = keyEvents("KeyZ", mods); await sendAll(cdp, e); await record(label, { events: e }); }
	await sendAll(cdp, keyEvents("Digit1")); await record("leave", { events: keyEvents("Digit1") });
	mergeCoverage(cov, await coverage(cdp));
	await dumpTraces(cdp, join(outDir, "raw", `${id}.keys.jsonl`));
	writeFileSync(join(outDir, "sessions", `${id}.keys.json`), JSON.stringify({ id: `${id}.keys`, setup, steps }));
	writeFileSync(join(outDir, "coverage", `${id}.keys.json`), JSON.stringify(cov));
	return { id: `${id}.keys`, steps: steps.length, stalls: cdp.stalls ?? 0 };
}

// Fix mode off (shell/FixTools.jsx, data-testid fix-mode): a pose drag over a take then previews a whole-take range
// (the pending IK edit) that Apply range (panels/RigControlPanel.jsx, ik-apply-range) keys, or undo drops.
async function fixoffSession(cdp, file) {
	const id = basename(file).replace(/\.cclayproject$/, "");
	const r = rng(hashOf(`${id}:fixoff`));
	const steps = [], cov = {};
	const record = async (kind, body) => { const row = { step: steps.length, kind, ...body }; try { row.state = await state(cdp); } catch (e) { row.stateError = String(e.message ?? e); } steps.push(row); };
	const at = async (selector) => cdp.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(selector)}); if (!b || b.disabled) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	await open(cdp, studioUrl, file);
	await still(cdp);
	const setup = await cdp.evaluate(`(() => { const c = window.__cozyclay; return { frameCount: c.frameCount, cast: (c.characters || []).map(e => ({ id: e.id, model: e.model, hidden: Boolean(e.hidden) })), active: Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null }; })()`);
	await dumpTraces(cdp, join(outDir, "raw", `${id}.fixoffload.jsonl`));
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	const last = Math.max(0, (setup.frameCount ?? 1) - 1), mid = Math.round(last / 2);
	await sendAll(cdp, keyEvents("Digit2")); await sleep(400); await settle(cdp, 4);
	await record("enter", { events: keyEvents("Digit2") });
	const toggle = await at('[data-testid="fix-mode"]');
	if (toggle) { const ev = clickEvents(toggle); await sendAll(cdp, ev); await record("fixmode", { events: ev }); }
	for (const [n, f] of [[0, Math.round(last / 4)], [1, mid]]) {
		await scrub(cdp, f);
		const { positions } = await cdp.evaluate(CONTROLS);
		const exposed = Object.entries(positions).filter(([, p]) => p.exposed).map(([t]) => t).sort();
		if (!exposed.length) { await record("scrub", { args: { frame: f } }); break; }
		const track = pick(r, exposed), angle = r() * Math.PI * 2, length = between(r, 20, 60);
		const focus = clickEvents(positions[track]); await sendAll(cdp, focus);
		const picks = (await cdp.evaluate(`window.__ikPickScreenPositions ? window.__ikPickScreenPositions().filter(p => p.trackId === ${JSON.stringify(track)} && p.part !== "hit-shaft" && p.part !== "hit-tip") : []`)) ?? [];
		const from = picks.length ? pick(r, picks) : positions[track];
		const drag = dragEvents(from, [Math.cos(angle) * length, Math.sin(angle) * length]); await sendAll(cdp, drag);
		const unfocus = clickEvents((await cdp.evaluate(CONTROLS)).positions[track] ?? positions[track]); await sendAll(cdp, unfocus);
		await record("drag", { args: { frame: f, track, part: from.part ?? "control", axis: from.axis ?? null }, events: [...focus, ...drag, ...unfocus] });
		// the first preview is applied as a range, the second is dropped by undo
		if (n === 0) { const b = await at('[data-testid="ik-apply-range"]'); if (b) { const ev = clickEvents(b); await sendAll(cdp, ev); await record("apply", { events: ev }); } }
		else { const ev = keyEvents("KeyZ", UNDO_MOD); await sendAll(cdp, ev); await record("undo", { events: ev }); }
	}
	if (toggle) { const ev = clickEvents(await at('[data-testid="fix-mode"]') ?? toggle); await sendAll(cdp, ev); await record("fixmode", { events: ev }); }
	await sendAll(cdp, keyEvents("Digit1")); await record("leave", { events: keyEvents("Digit1") });
	mergeCoverage(cov, await coverage(cdp));
	await dumpTraces(cdp, join(outDir, "raw", `${id}.fixoff.jsonl`));
	writeFileSync(join(outDir, "sessions", `${id}.fixoff.json`), JSON.stringify({ id: `${id}.fixoff`, setup, steps }));
	writeFileSync(join(outDir, "coverage", `${id}.fixoff.json`), JSON.stringify(cov));
	return { id: `${id}.fixoff`, steps: steps.length, stalls: cdp.stalls ?? 0 };
}

// --replay <run dir>: the same session again from the recorded one: the same scrubs, the same concrete events and the
// same actions with the same arguments, in the same order (nothing resolved against the page anew), with the trace
// dumps at the same points. A recorded "play" step (wall-clock playback) is played and then put on the frame the
// recording ended on, so the state after it is a function of the frame.
async function replaySession(cdp, file, recorded) {
	const id = basename(file).replace(/\.cclayproject$/, "");
	const sub = /\.(keys|fixoff)$/.exec(recorded.id)?.[1] ?? null, keys = sub !== null;
	const steps = [], cov = {};
	const record = async (row) => {
		try { row.state = await state(cdp); if (sub === "keys") { row.state.ghosts = await cdp.evaluate("window.__cozyclayPoseGhosts ?? null"); row.state.status = await cdp.evaluate("document.querySelector('.pose-key-status')?.textContent ?? null"); } } catch (e) { row.stateError = String(e.message ?? e); }
		steps.push(row);
	};
	await cdp.send("Profiler.takePreciseCoverage").catch(() => null);
	await open(cdp, studioUrl, file);
	await still(cdp);
	const setup = keys
		? await cdp.evaluate(`(() => { const c = window.__cozyclay; return { frameCount: c.frameCount, cast: (c.characters || []).map(e => ({ id: e.id, model: e.model, hidden: Boolean(e.hidden) })), active: Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null }; })()`)
		: await cdp.evaluate(`(() => { const c = window.__cozyclay; return { frameCount: c.frameCount, cast: (c.characters || []).map(e => ({ id: e.id, model: e.model, hidden: Boolean(e.hidden) })), rigs: Object.keys(c.rigs || {}), active: Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null }; })()`);
	if (keys) { await dumpTraces(cdp, join(outDir, "raw", `${id}.${sub}load.jsonl`)); await cdp.send("Profiler.takePreciseCoverage").catch(() => null); }
	for (const step of recorded.steps) {
		const row = { step: step.step, kind: step.kind, ...(step.args !== undefined ? { args: step.args } : {}), ...(step.events !== undefined ? { events: step.events } : {}) };
		if (step.kind === "scrub") await scrub(cdp, step.args.frame);
		else if (step.kind === "play") {
			await scrub(cdp, 0);
			await cdp.evaluate("window.__cozyclay.setPlaying(true)"); await sleep(step.args.ms); await cdp.evaluate("window.__cozyclay.setPlaying(false)"); await settle(cdp, 3);
			await scrub(cdp, step.state?.editor?.frame ?? 0);
		} else if (step.kind === "action") {
			const { id: action, ...args } = step.args;
			row.receipt = await run(cdp, action, args);
		} else if (step.kind === "fill") {
			if (step.events) { await sendAll(cdp, step.events); for (let i = 0; i < 40 && await cdp.evaluate("Boolean(document.querySelector('[data-fid=\"pose_fill\"]')?.disabled)"); i++) await sleep(250); }
		} else if (!step.events && step.args?.frame !== undefined) {
			// a step whose button was not there (disabled) is its scrub alone
			await scrub(cdp, step.args.frame);
		} else if (step.events) {
			// as recorded: a scrub to the step's frame before its events, but after them for the ghosts toggle
			if (step.kind !== "ghosts" && step.args?.frame !== undefined) await scrub(cdp, step.args.frame);
			await sendAll(cdp, step.events);
			if (step.kind === "ghosts" && step.args?.frame !== undefined) await scrub(cdp, step.args.frame);
			if (step.kind === "enter") { await sleep(400); await settle(cdp, 4); }
		}
		await record(row);
		if (!keys && step.kind === "load") { mergeCoverage(cov, await coverage(cdp)); await dumpTraces(cdp, join(outDir, "raw", `${id}.load.jsonl`)); }
		if (!keys && step.kind === "play") { mergeCoverage(cov, await coverage(cdp)); await dumpTraces(cdp, join(outDir, "raw", `${id}.play.jsonl`)); }
	}
	mergeCoverage(cov, await coverage(cdp));
	await dumpTraces(cdp, join(outDir, "raw", `${id}.${sub ?? "edit"}.jsonl`));
	const name = sub ? `${id}.${sub}` : id;
	writeFileSync(join(outDir, "sessions", `${name}.json`), JSON.stringify({ id: name, setup, steps }));
	writeFileSync(join(outDir, "coverage", `${name}.json`), JSON.stringify(cov));
	return { id: name, steps: steps.length, replayed: recorded.steps.length, stalls: cdp.stalls ?? 0 };
}

const resume = argv.includes("--resume");
const doneAlready = (n) => resume && existsSync(join(outDir, "sessions", n.replace(/\.cclayproject$/, phase === "edit" ? ".json" : `.${phase}.json`)));
const recordedIn = opt("--replay", null);
const files = readdirSync(projectsDir).filter(n => n.endsWith(".cclayproject")).sort().filter((n, i) => i % shards === shard).filter(n => !only || n.startsWith(only)).filter(n => !doneAlready(n))
	.filter(n => !recordedIn || existsSync(join(recordedIn, "sessions", n.replace(/\.cclayproject$/, phase === "edit" ? ".json" : `.${phase}.json`)))).map(n => resolvePath(projectsDir, n));
const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop); process.on("SIGINT", () => { stop(); process.exit(130); });
// no page call waits forever: a page that stops answering (a Mac display asleep stops its frames) fails the session,
// and a failed session gets a fresh Chrome (a wedged one would fail every project after it)
async function start() {
	const cdp = await launch({ cdpPort, children, cleanups });
	const plain = cdp.evaluate, raw = cdp.send;
	const bounded = (p, what) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(`${what}: no answer in 90 s`)), 90000))]);
	cdp.evaluate = (expression) => bounded(plain(expression), "page evaluation");
	cdp.send = (method, params) => bounded(raw(method, params), method);
	await cdp.send("Profiler.enable");
	await cdp.send("Profiler.startPreciseCoverage", { callCount: true, detailed: false });
	if (trace) await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: HOOK });
	return cdp;
}
async function restart(old) {
	try { old.close(); } catch {}
	for (const c of children.splice(0)) try { c.kill("SIGKILL"); } catch {}
	await sleep(1000);
	return start();
}
let cdp = await start();
let done = 0;
for (const file of files) {
	const t0 = Date.now();
	const from = opt("--replay", null);
	try { const res = from
		? await replaySession(cdp, file, JSON.parse(readFileSync(join(from, "sessions", basename(file).replace(/\.cclayproject$/, phase === "edit" ? ".json" : `.${phase}.json`)), "utf8")))
		: await (phase === "keys" ? keysSession : phase === "fixoff" ? fixoffSession : session)(cdp, file); console.log(JSON.stringify({ ...res, ms: Date.now() - t0 })); }
	catch (e) { console.log(JSON.stringify({ id: basename(file), error: String(e.message ?? e).slice(0, 300), ms: Date.now() - t0 })); cdp = await restart(cdp); }
	done++;
}
cdp.close(); stop();
console.log(JSON.stringify({ projects: done }));
process.exit(0);
