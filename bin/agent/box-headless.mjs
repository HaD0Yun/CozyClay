#!/usr/bin/env node
// A box or human project's agent turn with no browser: the agent works through its four tools on the native scene
// kernel (box-kernel-tools.mjs; a human project's eval also makes the motions it asks, human-kernel-tools.mjs) on a
// fresh project, until its reply; then the project document, the kernel-rendered video of the scene's shots and the
// agent's session log are written. A box turn's model reads what a box turn in the Studio reads on the kernel: the same
// system prompt (BOX_KERNEL_SPEC), the same tools and the same context shape; a human turn reads HUMAN_KERNEL_SPEC.
//
//   node --env-file=<provider env> bin/agent/box-headless.mjs --text <request> | --text-file <file>
//       --model <provider/id or cliproxy id> --out <dir> [--effort medium] [--then <follow-up>]... [--then-file <json list>]
//       [--config <dir>] [--size 1920x1080] [--turn-ms 2400000] [--form box|human] [--threads 0]
//       [--studio-video <script> --port-base <n>]
//
// --form human: a human project (CONTRACT-HUMAN.md). The motion writer runs on its own route (motion-writer.mjs
// writerRoute: the environment's proxy and COZYCLAY_MOTION_MODEL / COZYCLAY_MOTION_EFFORT, as the Studio launches it) and
// the figure look is COZYCLAY_FIGURE's, which must be the look the kernel's human project is of (cube). Its writer keeps
// its run records where the Studio's does (<config>/motion-runs). --threads: the kernel draws the video's frames on that
// many threads (0: one per core). --studio-video: after the kernel's video, the Studio of this tree draws the video of
// the same document (CONTRACT-HUMAN.md 6.2): `node <script> --project <file> --tree <this tree> --out <mp4> --port-base <n>`,
// which answers one JSON line ({ frames, seconds, renderer }) and fails loud; its video is video.mp4 and the kernel's
// video-kernel.mp4. Without it the kernel's video is video.mp4.
//
// <out> receives: project.cclayproject (the document as the agent left it, loadable by the Studio), video.mp4 (the last
// turn's scene: its shots back to back), video-t<k>.mp4 (after turn k of several), reply.txt, kernel-evals.jsonl (one
// line per eval the kernel answered), result.json (what happened, for a harness), kernel/ (the session's journal); a
// human turn also kernel-answers.jsonl (each JSON answer of the kernel's eval and fulfil calls, as the step log reads
// them) and motion-runs.jsonl (one line per motion the writer ran).
// A scene the agent left without a shot is filmed through one wide shot the run adds to a copy of the document
// (project-video.cclayproject); the agent's document and session stay without it. <out> must hold no kernel/ of an
// earlier run. The agent's session log is written where the Studio writes it (<config>/agent-sessions,
// COZYCLAY_CONFIG_DIR), in the same form.
// In a human project the kernel makes the script's recipes itself (crate cc-shape) and answers each motion ask (crate
// cc-told; only the writer's model session runs in the host); result.made counts who made the shapes and the motion
// answers: the kernel, or the host's JS by kind (none is left to it).
// Exit codes: 0 the turn(s) ended with a reply and a video, 1 something failed (result.json says what), 2 bad arguments,
// 3 the named model (or, in a human project, the motion writer's model) is not offered (nothing else is tried).
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { randomUUID } from "node:crypto";
import { startKernel } from "./kernel-process.mjs";
import { BOX_KERNEL_SPEC, boxKernelContext, createBoxKernelTools } from "./box-kernel-tools.mjs";

const REPO = resolve(fileURLToPath(new URL("../..", import.meta.url)));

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
 * drawn by the kernel (cozykernel, on the GPU). Frames of the timeline that no shot owns have no camera and are not in the video
 * (camera.frames_outside_shots counts them). A scene with no shot gets the base harness's default (one shot over the
 * whole timeline framing every person as a wide shot) in a COPY of the document: the agent's own session, its names
 * and what its answers told stay as the agent left them. One with no person either is drawn from the top (plan).
 * Returns { file, frames, camera, document? (the copy the video was drawn from, when the harness framed it) }.
 */
async function video({ kernel, session, file, turn, out, width, height, threads = null }) {
	const { document } = await kernel.call("doc", session, {});
	// the people a wide shot frames: box people, and in a human project its rig figures
	const person = c => c.model === "proxy-figure" || (document.form === "human" && c.model === "x-bot-tpose");
	const scene = sceneOf(document), frameCount = scene?.shotDocument?.frameCount ?? 360, people = (scene?.stage?.characters ?? []).filter(c => person(c) && !c.hidden);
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
	// threads: the frames drawn on that many threads (CONTRACT-HUMAN.md 6.1); a kernel that answers NOT_BUILT for it draws
	// them one by one, and the answer says so (drawn.threads)
	const drawn = { threads: threads ?? 1, ms: 0 };
	const frames = async params => {
		const t0 = Date.now();
		try {
			if (threads === null) return (await kernel.call("frames", from, params)).files;
			try { return (await kernel.call("frames", from, { ...params, threads })).files; } catch (error) {
				if (error?.code !== "NOT_BUILT") throw error;
				drawn.threads = `asked ${threads}; the kernel answered NOT_BUILT (${error.message}), so the frames were drawn one by one`;
				threads = null;
				return (await kernel.call("frames", from, params)).files;
			}
		} finally { drawn.ms += Date.now() - t0; }
	};
	try {
		// a human project: the whole timeline as the Studio's export records it (the kernel's timeline view, CONTRACT-HUMAN.md
		// 6.1), so the kernel's video and the Studio's hold the same frames; a kernel without that view draws the shots
		let timeline = false;
		if (document.form === "human") {
			try { files.push(...(await frames({ view: "timeline", width, height, dir }))); timeline = true; camera = { ...camera, view: "timeline", frames_drawn: files.length }; }
			// INVALID_ARGUMENT: a kernel without the view; NOT_FOUND: a scene with no shot, which the plan view draws below
			catch (error) { if (error?.code !== "INVALID_ARGUMENT" && error?.code !== "NOT_FOUND") throw error; }
		}
		if (timeline) { /* drawn */ } else if (shots.length) {
			for (const s of [...shots].sort((a, b) => a.startFrame - b.startFrame)) files.push(...(await frames({ shot: s.id, from: s.startFrame, to: s.endFrame, width, height, dir })));
			camera = { ...camera, frames_in_shots: files.length, frames_outside_shots: Math.max(0, frameCount - files.length) };
		} else {
			camera = { ...camera, view: "plan", note: `no shot${people.length ? "" : " and no person"}: the timeline is drawn from the top (plan view)` };
			files.push(...(await frames({ view: "plan", from: 0, to: frameCount - 1, width, height, dir })));
		}
	} finally { if (from !== session) await kernel.call("close", from, {}).catch(() => {}); }
	files.forEach((f, i) => renameSync(f, join(dir, `seq-${String(i).padStart(6, "0")}.png`)));
	const e0 = Date.now();
	encode(dir, files.length, file);
	rmSync(dir, { recursive: true, force: true });
	return { file, frames: files.length, camera, drawn: { ...drawn, encode_ms: Date.now() - e0 }, ...(copied && from !== session ? { document: copied } : {}) };
}

/**
 * The video of a document drawn by the Studio of this tree (CONTRACT-HUMAN.md 6.2): the script's command line, its last
 * stdout line as JSON. Returns { ok, file, frames, seconds, renderer, ms, error? }; never throws.
 */
function studioDrawn({ script, project, file, portBase, log }) {
	const t0 = Date.now();
	const r = spawnSync(process.execPath, [script, "--project", project, "--tree", REPO, "--out", file, "--port-base", String(portBase)], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, timeout: 30 * 60_000 });
	const lines = String(r.stdout ?? "").trim().split("\n").filter(Boolean);
	let said = null; try { said = JSON.parse(lines.at(-1) ?? ""); } catch { /* no answer line */ }
	const ms = Date.now() - t0;
	if (r.status !== 0 || !said || !existsSync(file)) {
		const why = `${said?.error ?? (String(r.stderr ?? "").trim().split("\n").at(-1) || r.error?.message || `exit ${r.status}`)}`;
		log(`the Studio's video of ${project} failed: ${why}`);
		return { ok: false, file: null, ms, error: why.slice(0, 400) };
	}
	return { ok: true, file, frames: said.frames ?? null, seconds: said.seconds ?? said.video_seconds ?? null, renderer: said.renderer ?? null, ms, way: said.way ?? `studio (${basename(script)})` };
}

/**
 * runHeadless({ text, then?, model, effort?, out, size?, turnMs?, runner?, form?, threads?, studioVideo?, portBase?, deps? }) -> { code, result }
 * runner: options for createAgentRunner (tests hand { models, fauxProvider }); with them the model checks are skipped.
 * form: "box" (default) or "human". threads: the kernel's drawing threads (0: one per core; null: the kernel's default).
 * studioVideo, portBase: the Studio-drawn video's script and ports (see the file header). deps: a human project's
 * runMotion deps (tests: a hand-written spec in place of the motion writer).
 */
export async function runHeadless({ text, then = [], model, effort = "medium", out, size = "1920x1080", turnMs = 40 * 60_000, runner: runnerOptions = null, form = "box", threads = 0, studioVideo = null, portBase = null, deps = null }) {
	const OUT = resolve(out), MODEL_KEY = model.includes("/") ? model : `cliproxy/${model}`, human = form === "human";
	const [width, height] = String(size).split("x").map(Number);
	mkdirSync(OUT, { recursive: true });
	const log = line => { const t = `[${human ? "human" : "box"}-headless ${new Date().toISOString().slice(11, 19)}] ${line}`; console.log(t); try { appendFileSync(join(OUT, "headless.log"), `${t}\n`); } catch { /* advisory */ } };
	const result = { ok: false, error: null, model: MODEL_KEY, effort, form, renderer: "kernel", turns: [], evals: 0, camera: null, video: null, frames: 0, project: null };
	const finish = code => { writeFileSync(join(OUT, "result.json"), `${JSON.stringify(result, null, "\t")}\n`); if (existsSync(join(OUT, "frames"))) rmSync(join(OUT, "frames"), { recursive: true, force: true }); return { code, result }; };
	// a journal of an earlier run would be continued by the kernel: this run starts a new project, so it asks for a clean folder
	if (existsSync(join(OUT, "kernel"))) { result.error = `${join(OUT, "kernel")} holds the kernel journal of an earlier run: name a new --out folder`; log(result.error); return finish(2); }
	if (!runnerOptions) {
		const missing = await modelOffered(MODEL_KEY).catch(error => `the model list could not be read: ${String(error?.message ?? error).slice(0, 160)}`);
		if (missing) { result.error = missing; log(missing); return finish(3); }
	}
	// a human project: the figure look the motion is written for, and the motion writer's own route, as a Studio launch has them
	let look = null, writer = null;
	if (human) {
		const { figureOf, lookBody } = await import("../../src/lowvis/studio/figure.js");
		look = figureOf(process.env);
		// the kernel's new human project is of the cube look's body (figureBody 0.943, CONTRACT-HUMAN.md 2.1)
		if (Math.abs(lookBody(look) - 0.943) > 1e-9) { result.error = `the figure look ${look} is not the look the kernel's human project is of (cube): set COZYCLAY_FIGURE=cube`; log(result.error); return finish(2); }
		result.look = look;
		if (studioVideo && !(Number.isInteger(portBase) && portBase >= 1024)) { result.error = "--studio-video needs --port-base"; log(result.error); return finish(2); }
		if (!runnerOptions) {
			const { writerRoute } = await import("./motion-writer.mjs");
			writer = await writerRoute({ env: process.env, models: null, picked: MODEL_KEY, conversation: null }).catch(() => null);
			if (!writer) { result.error = "the motion writer has no model to run on: the environment's proxy does not list COZYCLAY_MOTION_MODEL; no other model is used"; log(result.error); return finish(3); }
			result.writer = writer.label;
		}
	}
	const kernel = startKernel({ root: join(OUT, "kernel") });
	const session = "project", sessionId = `${human ? "human" : "box"}-${Date.now().toString(36)}-${randomUUID().slice(0, 8)}`;
	const controller = new AbortController(), timer = setTimeout(() => controller.abort(), turnMs * (1 + then.length));
	const stop = () => controller.abort();
	for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(sig, stop);
	let code = 1, runner = null;
	try {
		await kernel.call("new", session, { form: human ? "human" : "box" });
		const evals = join(OUT, "kernel-evals.jsonl");
		writeFileSync(evals, "");
		const onEval = e => { appendFileSync(evals, `${JSON.stringify({ at: Date.now(), ...e })}\n`); if (e.ok) { result.evals++; log(`cozykernel eval revision ${e.revision}`); } };
		let typed = text;
		const humanParts = human ? await import("./human-kernel-tools.mjs") : null;
		if (human) {
			writeFileSync(join(OUT, "kernel-answers.jsonl"), ""); writeFileSync(join(OUT, "motion-runs.jsonl"), ""); result.motions = [];
			// who made each part of the answers: the kernel, or the JS of the host for the cases the kernel leaves to it (by kind)
			result.made = { shapes: { kernel: 0, js: {} }, motion_answers: { kernel: 0, js: {} } };
		}
		const tools = human
			? humanParts.createHumanKernelTools({ kernel, session, words: () => typed, figure: look, writer, onEval, deps,
				// each JSON answer of the kernel's eval and fulfil calls, as the host logs it (the run's step log reads it)
				onAnswer: ({ method, answer, ms }) => appendFileSync(join(OUT, "kernel-answers.jsonl"), `${JSON.stringify({ at: Date.now(), method, ms, answer: JSON.stringify(answer) })}\n`),
				onShapes: tally => {
					const shapes = result.made.shapes;
					shapes.kernel += tally.kernel;
					for (const [kind, n] of Object.entries(tally.js)) shapes.js[kind] = (shapes.js[kind] ?? 0) + n;
					log(`[kernel-shapes] ${tally.kernel} recipe(s) made by the kernel (cc-shape), ${Object.values(tally.js).reduce((a, b) => a + b, 0)} by the JS functions${Object.keys(tally.js).length ? ` (${Object.entries(tally.js).map(([k, n]) => `${k} ${n}`).join(", ")})` : ""}`);
				},
				onRun: run => {
					// the motion's answer (the writer's request and scene, the install and its told fields) is made by the kernel
					// (`answer`, crate cc-told); only the writer's model session runs in the host (human-kernel-motion.mjs)
					const answers = result.made.motion_answers;
					if (run.by === "kernel") answers.kernel++; else answers.js[run.by ?? "host"] = (answers.js[run.by ?? "host"] ?? 0) + 1;
					const row = { at: Date.now(), ask: run.ask.id, name: run.name, installed: run.installed, ms: run.ms, ...(run.error ? { error: run.error } : {}) }; result.motions.push(row); appendFileSync(join(OUT, "motion-runs.jsonl"), `${JSON.stringify(row)}\n`); log(`motion ${run.ask.id}: ${run.installed ? "installed" : "not installed"} after ${Math.round(run.ms / 1000)} s${run.error ? ` (${run.error})` : ""}`); } })
			: createBoxKernelTools({ kernel, session, onEval });
		const [{ createAgentRunner }, { createSessionStore }] = await Promise.all([import("./agent-runner.mjs"), import("./session-store.mjs")]);
		const sessionStore = createSessionStore();
		runner = createAgentRunner({ sessionStore, env: process.env, ...(runnerOptions ?? {}) });
		const modelSession = await runner.openSession(sessionId, { surface: "studio" });
		const texts = [text, ...then];
		for (let k = 1; k <= texts.length; k++) {
			const turn = { turn: k, sent_at: Date.now(), reply: "", error: null, tools: [] };
			result.turns.push(turn);
			log(`turn ${k} of ${texts.length}: sent`);
			typed = texts[k - 1];
			const context = human ? await humanParts.humanKernelContext(kernel, session) : await boxKernelContext(kernel, session);
			for await (const frame of modelSession.start({ surface: "studio", sessionId, model: MODEL_KEY, effort, text: texts[k - 1], studioContextText: context, systemPrompt: human ? humanParts.HUMAN_KERNEL_SPEC : BOX_KERNEL_SPEC, tools, reportCost: true, reportModel: true, signal: controller.signal, emit: () => {}, meta: { sceneName: human ? "Human previs" : "Box previs", firstText: text } })) {
				if (frame.type === "text.delta") turn.reply += frame.text ?? "";
				else if (frame.type === "tool.start") turn.tools.push({ tool: frame.name, at: Date.now() });
				else if (frame.type === "tool.done") Object.assign(turn.tools.at(-1) ?? {}, { ok: frame.ok, ms: frame.elapsedMs });
				else if (frame.type === "error") turn.error = `${frame.code}: ${frame.message}`;
				else if (frame.type === "done") { turn.cost = frame.cost ?? null; turn.model = frame.turnModel ?? null; }
			}
			turn.ended_at = Date.now();
			log(`turn ${k}: ended after ${Math.round((turn.ended_at - turn.sent_at) / 1000)} s${turn.error ? `, ${turn.error}` : ""}`);
			if (turn.error) throw new Error(`turn ${k}: ${turn.error}`);
			const last = k === texts.length, name = last ? "video" : `video-t${k}`, file = join(OUT, `${name}${studioVideo ? "-kernel" : ""}.mp4`), t0 = Date.now();
			const made = await video({ kernel, session, file, turn: k, out: OUT, width, height, threads });
			turn.video = { file, frames: made.frames, ms: Date.now() - t0, drawn: made.drawn, way: "kernel" };
			turn.camera = made.camera;
			log(`turn ${k}: ${made.frames} frames drawn by the kernel and encoded in ${Math.round((Date.now() - t0) / 1000)} s (camera by ${made.camera.by}; threads ${made.drawn.threads})`);
			// the document the video is drawn from: the agent's, or the copy that holds the harness's shot
			const filmed = join(OUT, last ? "project-video.cclayproject" : `project-video-t${k}.cclayproject`);
			if (made.document) writeFileSync(filmed, `${JSON.stringify(made.document, null, 2)}\n`);
			if (studioVideo) {
				const source = made.document ? filmed : join(OUT, `project-t${k}.cclayproject`);
				if (!made.document) writeFileSync(source, `${JSON.stringify((await kernel.call("doc", session, {})).document, null, 2)}\n`);
				const drawnByStudio = studioDrawn({ script: studioVideo, project: source, file: join(OUT, `${name}.mp4`), portBase, log });
				turn.studio_video = drawnByStudio;
				log(`turn ${k}: ${drawnByStudio.ok ? `${drawnByStudio.frames} frames drawn by the Studio in ${Math.round(drawnByStudio.ms / 1000)} s (${drawnByStudio.renderer})` : `the Studio did not draw the video: ${drawnByStudio.error}`}`);
				if (!drawnByStudio.ok) throw new Error(`turn ${k}: the Studio did not draw the video: ${drawnByStudio.error}`);
			}
			if (last) {
				result.video = join(OUT, "video.mp4"); result.frames = studioVideo ? turn.studio_video.frames ?? made.frames : made.frames; result.camera = made.camera;
				result.video_way = studioVideo ? "studio" : "kernel";
				result.kernel_video = { file, frames: made.frames, ms: turn.video.ms, drawn: made.drawn };
				if (studioVideo) Object.assign(result, { studio_video: turn.studio_video, renderer: turn.studio_video.renderer ?? "studio" });
				if (made.document) result.project_video = filmed;
			}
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

const usage = message => { console.error(`box-headless: ${message}\nusage: box-headless.mjs --text <request> | --text-file <file> --model <id> --out <dir> [--effort medium] [--then <text>]... [--then-file <json list>] [--config <dir>] [--size WxH] [--turn-ms n] [--form box|human] [--threads n] [--studio-video <script> --port-base <n>]`); process.exit(2); };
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
	const form = opt.form ?? "box", threads = Number(opt.threads ?? 0), portBase = opt["port-base"] === undefined ? null : Number(opt["port-base"]);
	if (!["box", "human"].includes(form)) usage("--form is box or human");
	if (!(Number.isInteger(threads) && threads >= 0 && threads <= 256)) usage("--threads is a whole number from 0 to 256");
	if (opt["studio-video"] && !existsSync(opt["studio-video"])) usage(`--studio-video ${opt["studio-video"]} does not exist`);
	const { code } = await runHeadless({ text: opt.text, then: opt.then, model: opt.model, effort: opt.effort ?? "medium", out: opt.out, size: `${w}x${h}`, turnMs: Number(opt["turn-ms"] ?? 40 * 60_000), form, threads, studioVideo: opt["studio-video"] ? resolve(opt["studio-video"]) : null, portBase });
	process.exit(code);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await cli();
