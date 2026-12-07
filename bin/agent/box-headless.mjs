#!/usr/bin/env node
// A box project's agent turn with no browser: the agent works through its four tools on the native scene kernel
// (box-kernel-tools.mjs) on a fresh box project, until its reply; then the project document, the kernel-rendered video
// of the scene's shots and the agent's session log are written. The model reads what a box turn in the Studio reads
// on the kernel: the same system prompt (BOX_KERNEL_SPEC), the same tools and the same context shape.
//
//   node --env-file=<provider env> bin/agent/box-headless.mjs --text <request> | --text-file <file>
//       --model <provider/id or cliproxy id> --out <dir> [--effort medium] [--then <follow-up>]... [--then-file <json list>]
//       [--config <dir>] [--size 1920x1080] [--turn-ms 2400000]
//
// <out> receives: project.cclayproject (the document as the agent left it, loadable by the Studio), video.mp4 (the last
// turn's scene: its shots back to back), video-t<k>.mp4 (after turn k of several), reply.txt, kernel-evals.jsonl (one
// line per eval the kernel answered), result.json (what happened, for a harness), kernel/ (the session's journal).
// A scene the agent left without a shot is filmed through one wide shot the run adds to a copy of the document
// (project-video.cclayproject); the agent's document and session stay without it. <out> must hold no kernel/ of an
// earlier run. The agent's session log is written where the Studio writes it (<config>/agent-sessions,
// COZYCLAY_CONFIG_DIR), in the same form.
// Exit codes: 0 the turn(s) ended with a reply and a video, 1 something failed (result.json says what), 2 bad arguments,
// 3 the named model is not offered (nothing else is tried).
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { randomUUID } from "node:crypto";
import { startKernel } from "./kernel-process.mjs";
import { BOX_KERNEL_SPEC, boxKernelContext, createBoxKernelTools } from "./box-kernel-tools.mjs";

const FPS = 24;
const sceneOf = d => { const all = d?.scenes?.scenes ?? []; return all.find(s => s.id === d?.scenes?.activeSceneId) ?? all[0]; };

/** The named model must be offered by its provider; no other model is tried (the proxy's own list, as box-run reads it). */
async function modelOffered(MODEL_KEY) {
	const slash = MODEL_KEY.indexOf("/"), provider = MODEL_KEY.slice(0, slash), id = MODEL_KEY.slice(slash + 1);
	if (provider === "cliproxy" && process.env.CLIPROXY_BASE_URL) {
		const base = process.env.CLIPROXY_BASE_URL.replace(/\/+$/, "").replace(/\/v1$/, "");
		const listed = await fetch(`${base}/v1/models`, { headers: { authorization: `Bearer ${process.env.CLIPROXY_API_KEY ?? ""}` }, signal: AbortSignal.timeout(20_000) }).then(r => r.json()).then(j => (j.data ?? []).map(m => m.id));
		if (!listed.includes(id)) return `the model proxy does not list ${id}; no other model is used`;
	}
	const { createModels, resolveModel } = await import("./providers.mjs");
	try { await resolveModel(MODEL_KEY, { models: await createModels({ env: process.env }) }); } catch (error) { return `${MODEL_KEY} is not offered: ${error.message}`; }
	return null;
}

/** ffmpeg: numbered PNGs at FPS into an H.264 mp4 (mpeg4 when this ffmpeg has no H.264 encoder). */
function encode(dir, count, file) {
	const common = ["-y", "-loglevel", "error", "-framerate", String(FPS), "-i", join(dir, "seq-%06d.png"), "-frames:v", String(count), "-pix_fmt", "yuv420p"];
	let r = spawnSync("ffmpeg", [...common, "-c:v", "libx264", "-crf", "20", "-preset", "veryfast", file], { encoding: "utf8" });
	if (r.status !== 0) r = spawnSync("ffmpeg", [...common, "-c:v", "mpeg4", "-q:v", "3", file], { encoding: "utf8" });
	if (r.status !== 0) throw new Error(`ffmpeg could not encode the frames: ${(r.stderr || r.error?.message || "").trim().split("\n").at(-1)}`);
}

/**
 * The video of the scene as it is: every shot from its first to its last frame, in start order, through its camera,
 * drawn by the kernel (cc-render). Frames of the timeline that no shot owns have no camera and are not in the video
 * (camera.frames_outside_shots counts them). A scene with no shot gets the base harness's default (one shot over the
 * whole timeline framing every person as a wide shot) in a COPY of the document: the agent's own session, its names
 * and what its answers told stay as the agent left them. One with no person either is drawn from the top (plan).
 * Returns { file, frames, camera, document? (the copy the video was drawn from, when the harness framed it) }.
 */
async function video({ kernel, session, file, turn, out, width, height }) {
	const { document } = await kernel.call("doc", session, {});
	const scene = sceneOf(document), frameCount = scene?.shotDocument?.frameCount ?? 360, people = (scene?.stage?.characters ?? []).filter(c => c.model === "proxy-figure" && !c.hidden);
	let from = session, shots = scene?.shotDocument?.shots ?? [], copied = null;
	let camera = { by: shots.length ? "agent" : "none", shots_after_turn: shots.length };
	if (!shots.length && people.length) {
		// the base harness (box-run.mjs): shot.create, setRange 0..frameCount, frame every person as a "wide shot"; over=shot
		// is refused for box people by the kernel as by the base page, so the shot is held from its start
		const copy = `video-t${turn}`, script = `harness_wide = shot(0, ${frameCount}, size=wide)`;
		try {
			await kernel.call("open", copy, { document });
			const obs = await kernel.call("eval", copy, { script });
			copied = (await kernel.call("doc", copy, {})).document;
			from = copy; shots = sceneOf(copied)?.shotDocument?.shots ?? [];
			camera = { by: "harness", shots_after_turn: 0, actions: [`eval ${script} (in a copy of the document): ${obs.text.split("\n")[0]}`] };
		} catch (error) {
			camera = { by: "harness", shots_after_turn: 0, actions: [`eval ${script} (in a copy of the document): ${error.message}`] };
			await kernel.call("close", copy, {}).catch(() => {});
		}
	}
	const dir = join(out, "frames");
	rmSync(dir, { recursive: true, force: true });
	mkdirSync(dir, { recursive: true });
	const files = [];
	try {
		if (shots.length) {
			for (const s of [...shots].sort((a, b) => a.startFrame - b.startFrame)) files.push(...(await kernel.call("frames", from, { shot: s.id, from: s.startFrame, to: s.endFrame, width, height, dir })).files);
			camera = { ...camera, frames_in_shots: files.length, frames_outside_shots: Math.max(0, frameCount - files.length) };
		} else {
			camera = { ...camera, view: "plan", note: `no shot${people.length ? "" : " and no person"}: the timeline is drawn from the top (plan view)` };
			files.push(...(await kernel.call("frames", from, { view: "plan", from: 0, to: frameCount - 1, width, height, dir })).files);
		}
	} finally { if (from !== session) await kernel.call("close", from, {}).catch(() => {}); }
	files.forEach((f, i) => renameSync(f, join(dir, `seq-${String(i).padStart(6, "0")}.png`)));
	encode(dir, files.length, file);
	rmSync(dir, { recursive: true, force: true });
	return { file, frames: files.length, camera, ...(copied && from !== session ? { document: copied } : {}) };
}

/**
 * runHeadless({ text, then?, model, effort?, out, size?, turnMs?, runner? }) -> { code, result }
 * runner: options for createAgentRunner (tests hand { models, fauxProvider }); with them the model check is skipped.
 */
export async function runHeadless({ text, then = [], model, effort = "medium", out, size = "1920x1080", turnMs = 40 * 60_000, runner: runnerOptions = null }) {
	const OUT = resolve(out), MODEL_KEY = model.includes("/") ? model : `cliproxy/${model}`;
	const [width, height] = String(size).split("x").map(Number);
	mkdirSync(OUT, { recursive: true });
	const log = line => { const t = `[box-headless ${new Date().toISOString().slice(11, 19)}] ${line}`; console.log(t); try { appendFileSync(join(OUT, "headless.log"), `${t}\n`); } catch { /* advisory */ } };
	const result = { ok: false, error: null, model: MODEL_KEY, effort, renderer: "kernel", turns: [], evals: 0, camera: null, video: null, frames: 0, project: null };
	const finish = code => { writeFileSync(join(OUT, "result.json"), `${JSON.stringify(result, null, "\t")}\n`); if (existsSync(join(OUT, "frames"))) rmSync(join(OUT, "frames"), { recursive: true, force: true }); return { code, result }; };
	// a journal of an earlier run would be continued by the kernel: this run starts a new project, so it asks for a clean folder
	if (existsSync(join(OUT, "kernel"))) { result.error = `${join(OUT, "kernel")} holds the kernel journal of an earlier run: name a new --out folder`; log(result.error); return finish(2); }
	if (!runnerOptions) {
		const missing = await modelOffered(MODEL_KEY).catch(error => `the model list could not be read: ${String(error?.message ?? error).slice(0, 160)}`);
		if (missing) { result.error = missing; log(missing); return finish(3); }
	}
	const kernel = startKernel({ root: join(OUT, "kernel") });
	const session = "project", sessionId = `box-${Date.now().toString(36)}-${randomUUID().slice(0, 8)}`;
	const controller = new AbortController(), timer = setTimeout(() => controller.abort(), turnMs * (1 + then.length));
	const stop = () => controller.abort();
	for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(sig, stop);
	let code = 1, runner = null;
	try {
		await kernel.call("new", session, { form: "box" });
		const evals = join(OUT, "kernel-evals.jsonl");
		writeFileSync(evals, "");
		const tools = createBoxKernelTools({ kernel, session, onEval: e => { appendFileSync(evals, `${JSON.stringify({ at: Date.now(), ...e })}\n`); if (e.ok) { result.evals++; log(`cozykernel eval revision ${e.revision}`); } } });
		const [{ createAgentRunner }, { createSessionStore }] = await Promise.all([import("./agent-runner.mjs"), import("./session-store.mjs")]);
		const sessionStore = createSessionStore();
		runner = createAgentRunner({ sessionStore, env: process.env, ...(runnerOptions ?? {}) });
		const modelSession = await runner.openSession(sessionId, { surface: "studio" });
		const texts = [text, ...then];
		for (let k = 1; k <= texts.length; k++) {
			const turn = { turn: k, sent_at: Date.now(), reply: "", error: null, tools: [] };
			result.turns.push(turn);
			log(`turn ${k} of ${texts.length}: sent`);
			const context = await boxKernelContext(kernel, session);
			for await (const frame of modelSession.start({ surface: "studio", sessionId, model: MODEL_KEY, effort, text: texts[k - 1], studioContextText: context, systemPrompt: BOX_KERNEL_SPEC, tools, reportCost: true, reportModel: true, signal: controller.signal, emit: () => {}, meta: { sceneName: "Box previs", firstText: text } })) {
				if (frame.type === "text.delta") turn.reply += frame.text ?? "";
				else if (frame.type === "tool.start") turn.tools.push({ tool: frame.name, at: Date.now() });
				else if (frame.type === "tool.done") Object.assign(turn.tools.at(-1) ?? {}, { ok: frame.ok, ms: frame.elapsedMs });
				else if (frame.type === "error") turn.error = `${frame.code}: ${frame.message}`;
				else if (frame.type === "done") { turn.cost = frame.cost ?? null; turn.model = frame.turnModel ?? null; }
			}
			turn.ended_at = Date.now();
			log(`turn ${k}: ended after ${Math.round((turn.ended_at - turn.sent_at) / 1000)} s${turn.error ? `, ${turn.error}` : ""}`);
			if (turn.error) throw new Error(`turn ${k}: ${turn.error}`);
			const last = k === texts.length, file = join(OUT, last ? "video.mp4" : `video-t${k}.mp4`), t0 = Date.now();
			const made = await video({ kernel, session, file, turn: k, out: OUT, width, height });
			turn.video = { file, frames: made.frames, ms: Date.now() - t0 };
			turn.camera = made.camera;
			if (last) {
				result.video = file; result.frames = made.frames; result.camera = made.camera;
				// the document the last video was drawn from, when it is not the agent's own (the harness's shot in a copy)
				if (made.document) { writeFileSync(join(OUT, "project-video.cclayproject"), `${JSON.stringify(made.document, null, 2)}\n`); result.project_video = join(OUT, "project-video.cclayproject"); }
			}
			log(`turn ${k}: ${made.frames} frames drawn by the kernel and encoded in ${Math.round((Date.now() - t0) / 1000)} s (camera by ${made.camera.by})`);
		}
		writeFileSync(join(OUT, "reply.txt"), result.turns.map(t => t.reply).join("\n\n---\n\n"));
		const { document } = await kernel.call("doc", session, {});
		writeFileSync(join(OUT, "project.cclayproject"), `${JSON.stringify(document, null, 2)}\n`);
		result.project = join(OUT, "project.cclayproject");
		result.summary = await kernel.call("revision", session, {});
		result.session = { id: sessionId, dir: sessionStore.dir, files: readdirSync(sessionStore.dir).filter(f => f.startsWith(sessionId)) };
		result.ok = true; code = 0;
	} catch (error) {
		result.error = String(error?.message ?? error);
		log(`FAILED: ${result.error}`);
	} finally {
		clearTimeout(timer);
		for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"]) process.off(sig, stop);
		await runner?.close().catch(() => {});
		await kernel.close();
	}
	return finish(code);
}

const usage = message => { console.error(`box-headless: ${message}\nusage: box-headless.mjs --text <request> | --text-file <file> --model <id> --out <dir> [--effort medium] [--then <text>]... [--then-file <json list>] [--config <dir>] [--size WxH] [--turn-ms n]`); process.exit(2); };
async function cli() {
	const opt = { then: [] }, argv = process.argv.slice(2);
	for (let i = 0; i < argv.length; i += 2) {
		const key = argv[i]?.replace(/^--/, ""), value = argv[i + 1];
		if (!argv[i]?.startsWith("--") || value === undefined) usage(`bad argument ${argv[i]}`);
		if (key === "then") opt.then.push(value); else opt[key] = value;
	}
	if (opt["text-file"]) opt.text = readFileSync(opt["text-file"], "utf8");
	if (opt["then-file"]) opt.then.push(...JSON.parse(readFileSync(opt["then-file"], "utf8")));
	if (typeof opt.text !== "string" || !opt.text.trim()) usage("--text or --text-file is missing");
	if (!opt.model) usage("--model is missing");
	if (!opt.out) usage("--out is missing");
	if (opt.then.some(t => typeof t !== "string" || !t.trim())) usage("a follow-up (--then) is empty");
	const [w, h] = (opt.size ?? "1920x1080").split("x").map(Number);
	if (!(w >= 16 && h >= 16 && w <= 4096 && h <= 4096 && w % 2 === 0 && h % 2 === 0)) usage("--size is WxH, even numbers of pixels from 16 to 4096");
	if (opt.config) process.env.COZYCLAY_CONFIG_DIR = resolve(opt.config);
	const { code } = await runHeadless({ text: opt.text, then: opt.then, model: opt.model, effort: opt.effort ?? "medium", out: opt.out, size: `${w}x${h}`, turnMs: Number(opt["turn-ms"] ?? 40 * 60_000) });
	process.exit(code);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await cli();
