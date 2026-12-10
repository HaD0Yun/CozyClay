// The lowvis authoring loop on CozyClay's pi agent loop (pi-agent-core's Agent on a pi-ai model), not on Claude Code.
//   const run = await runScene({ name, request, model, effort, images });   // also written to <run folder>/run.json (bin/agent/motion-files.mjs)
// The model gets the system prompt (the kernel's told.prompt: cc-told pi/prompt.rs), the user's request (with the pictures given with it) and one tool,
// motion (the kernel's compile.* tool, which the caller gives: bin/agent/human-kernel-motion.mjs kernelCompileTool). It has no files.
// Every text and table of the engine this file uses comes from the kernel module (bin/agent/motion-engine.mjs toldRead,
// cc-kernel told.rs told.*); this file keeps the model session, the tool loop and the run record.
// Context: the system prompt, the request and the conversation. Only the latest call's images stay in it: older
// tool results are sent as their text. On the anthropic-messages wire no block a request sent changes in a later one,
// so each request reads from the prompt cache all the conversation before its newest result (wire.mjs).
// The model id and effort are the asked ones or the run fails: nothing here falls back to another model or effort.
// The effort is checked in the request where this file knows its place: an anthropic-messages request on the environment's
// proxy. Through a sign-in of the Studio (writer), and on another wire format, the provider layer shapes the request as it
// does for the Studio agent's turns: the model id is checked, the effort is handed to that layer (served.effortNote says which).
// A model or proxy error is retried as the Studio agent's requests are (bin/agent/agent-stream.mjs: a transient
// failure before any answer of the request reached the run); one that stays ends the run as an infrastructure error.
// Safety limits against a runaway loop only (40 motion calls, 30 minutes); a run says when one was hit.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Agent } from "@earendil-works/pi-agent-core";
import * as ai from "@earendil-works/pi-ai";
import { Type } from "typebox";
import { createRetryingStream } from "../../../bin/agent/agent-stream.mjs";
import { cliproxyBase, cliproxyLiveModel, cliproxyProvider } from "../../../bin/agent/cliproxy-provider.mjs";
import { proxyListed } from "../../../bin/agent/motion-writer.mjs";
import { toldRead } from "../../../bin/agent/motion-engine.mjs";
import { auditCalls } from "./audit.mjs";
import { countsOf } from "./run-counts.mjs";
import { runFiles } from "../../../bin/agent/motion-files.mjs";
import { latestImagesOnly, wireForCache } from "./wire.mjs";
import { figureOf, lookBody } from "../studio/figure.js";

export const DEFAULT_MODEL = "claude-fable-5-2", DEFAULT_EFFORT = "medium";
const SAFETY = Object.freeze({ shots: 40, ms: 30 * 60_000 });
const MAX_IMAGES = 4;
const round = v => Math.round(v);

const MOTION_PARAMETERS = Type.Object({
	scene: Type.Optional(Type.Object({
		frames: Type.Number(),
		characters: Type.Array(Type.Object({ id: Type.String(), at: Type.Array(Type.Number()), heading: Type.Number() })),
		props: Type.Optional(Type.Array(Type.Object({ id: Type.String(), size: Type.Optional(Type.Array(Type.Number())), line: Type.Optional(Type.Object({ length: Type.Number(), thick: Type.Number() })), at: Type.Array(Type.Number()), turn: Type.Optional(Type.Number()), moves: Type.Optional(Type.Boolean()), shape: Type.Optional(Type.String()) }))),
	}, { description: "The scene: in the first call, then only when it changes." })),
	spec: Type.Optional(Type.Record(Type.String(), Type.Array(Type.Any()), { description: "The motion spec: { <characterId or propId>: [[frame, verb, options], ...] }. It replaces the kept spec whole." })),
	look: Type.Optional(Type.Object({
		frames: Type.Optional(Type.Array(Type.Number())), view: Type.Optional(Type.String()), focus: Type.Optional(Type.Union([Type.String(), Type.Object({ joint: Type.String(), of: Type.String() })])), props: Type.Optional(Type.String()),
	}, { description: "Other frames (at most 12), another view (three, side, front, top), a close framing on one id or joint ({ joint, of }), props \"outline\" for props as edges, in place of the default sheet." })),
});
const MOTION_DESCRIPTION = "Compiles the scene and spec, checks the clip, returns check numbers and contact sheets. Keeps the last scene and spec: send only what changed.";
const EDIT_PARAMETER = Type.Optional(Type.Record(Type.String(), Type.Any(), { description: "Changes in place of spec: { <id>: [[frame, verb, options], ...] } replaces that id's action of the same frame and verb, or adds it; [frame, verb, null] removes it; { <id>: { field: value } } sets scene fields; <id>: null removes it; frames: n." }));
// the report and what the code reads of it, as fields (words): the prose is the user's, missing and install are read (motion-run.mjs)
const REPORT_PARAMETER = Type.Optional(Type.String({ description: "Your closing report, 2 or 3 sentences in the user's language, with the call of your last compile or alone after it. It is taken, and the run ends after that call, when you have read a compile before it and no row of that compile is new or worse than in the compile before; else the answer says why and the run goes on." }));
const MISSING_PARAMETER = Type.Optional(Type.String({ description: "With report: what the engine could not express, or none." }));
const INSTALL_PARAMETER = Type.Optional(Type.Boolean({ description: "With report: false keeps your last compile out of the Studio (the report says why); left out, it is installed." }));
const BODY_CHARACTER = Type.Object({ id: Type.String(), at: Type.Array(Type.Number()), heading: Type.Number(), scale: Type.Optional(Type.Number()), tint: Type.Optional(Type.String()) });
/** The tool parameters of a variant (f: its features, told.prompt): the edit argument, and a character's scale and tint, only where the variant has them. */
function motionParameters(f) {
	const scene = f.body ? Type.Optional(Type.Object({ ...MOTION_PARAMETERS.properties.scene.properties, characters: Type.Array(BODY_CHARACTER) }, { description: MOTION_PARAMETERS.properties.scene.description })) : MOTION_PARAMETERS.properties.scene;
	return f.edit || f.body ? Type.Object({ ...MOTION_PARAMETERS.properties, scene, ...(f.edit ? { edit: EDIT_PARAMETER } : {}), ...(f.words ? { report: REPORT_PARAMETER, missing: MISSING_PARAMETER, install: INSTALL_PARAMETER } : {}) }) : MOTION_PARAMETERS;
}

/** The pi model for `id` on the CLIProxyAPI the environment names. Throws when the proxy does not list the id. */
async function resolveModel(id, env) {
	const key = env.CLIPROXY_API_KEY;
	if (!env.CLIPROXY_BASE_URL || !key) throw new Error("CLIPROXY_BASE_URL and CLIPROXY_API_KEY must be set");
	const listed = await proxyListed(`${cliproxyBase({ env })}/v1`, key, id, { again: true }); // the list the route was chosen by, when it was asked within the minute (motion-writer.mjs)
	if (!listed) throw new Error(`the proxy does not list the model ${id}`);
	const provider = await cliproxyProvider({ env }), known = provider.getModels();
	let model = known.find(m => m.id === id), entry = "pi catalogue";
	if (!model) { // the proxy serves an id pi's catalogue does not know yet: the same id, on the wire settings of its family
		model = cliproxyLiveModel(id, listed.owned_by, known);
		if (!model) throw new Error(`no wire format is known for the model ${id} (owner ${listed.owned_by})`);
		entry = "built for this id from pi's newest entry of the same family";
		const all = provider.getModels.bind(provider);
		provider.getModels = () => [...all(), model];
	}
	const models = ai.createModels();
	models.setProvider(provider);
	return { models, model, entry };
}

/**
 * Runs one request to its end. Returns the run record (also written to <outDir>/run.json).
 * keepImages: "latest" (default) or "all". log(line) gets one line per event.
 * variant: one of the kernel's variants (told.variants; default "base"): the system prompt and the numbers the model is told (told.prompt, the tool).
 * off: the feature flags of the variant switched off by name (told.off).
 * images: pictures given with the request, [{ data: <base64>, mimeType }], at most MAX_IMAGES. The record keeps their count only.
 * bodies: { <character id>: { scale?, tint? } }: what a character the request names already has (the tool's option).
 * env.COZYCLAY_FIGURE: the look the Studio draws characters in (src/lowvis/studio/figure.js figureOf; unset: the cube look): its body is the figure at
 * scale 1, which the system prompt states (told.prompt body) and the tool builds (its figure option).
 * shapes: { <prop id>: { h, parts } | null }, the drawn shapes a Studio has (the tool's option; none given: no Studio);
 * reshape(): async, the ones it has now, asked before each motion call (a failure keeps the last ones). The record keeps
 * the ids of the props each call compiled with a shape (calls.shots[].shapes) and reshape: { ok, failed, error, ms } (the
 * last failure's message; ms: the time of all reshape calls, each call's in calls.shots[].reshapeMs, before its atMs and
 * outside its ms, so toolMs keeps the compiles alone).
 * inbox: a steer inbox (bin/agent/steer-inbox.mjs): what the user sends while the run goes reaches the model as a user
 * message between its steps; the inbox is closed when the run ends. The record does not keep these messages.
 * Each compile in calls.shots[] keeps rows: { told, quiet (counted as unchanged, not listed), unlisted (past the bound) }
 * and unchanged: { same, changed, by, against: "previous" | "kept" } (span.mjs), or null when not compared; reused: the n of
 * the compile whose build it answered from (the same scene and spec as built; buildMs 0); in a run from
 * a kept motion also sinceKept: { same, changed, by }, that compile against the kept motion compiled (the last one's: what
 * the run changed of that motion in all).
 * kept: { scene?, spec } of the motion before this one, which the tool starts from (the tool's kept option): a call may then
 * send only an edit, a scene or a look. A compile whose spec came from it by edits alone logs "kept-spec".
 * onCompiled({ n, scene, spec, clip }): after each compile that went through (after its log line), with the scene and spec
 * it compiled (as the run's final holds them) and the file its clip was just written to (the next compile writes it again),
 * and told: the lines of the engine's rows that call told the model. A call that placed a scene with no
 * spec yet calls it with placed: true, spec {} and the clip of that scene standing; the record keeps the first
 * time as placedMs. A call whose report was taken ends the run after it: the record's report is that text
 * and reportedOn that call's n.
 * onSceneSent({ scene, atMs }): once per motion call that sends a scene, as soon as the scene of the call has streamed whole
 * (the call's arguments have gone on past it, or the call has ended), before the rest of the call and its compile; the
 * record keeps the first time as sceneSentMs.
 * writer: { models, model, provider, via, secrets, refused? } (bin/agent/motion-writer.mjs): the pi model on the Studio's
 * provider registry, its credentials and transport, in place of the CLIProxyAPI the environment names; the record keeps
 * provider, via and refused ({ provider, model }: the sign-in that refused the motion model, so this model writes), and scrubs secrets. The request is then that layer's for its provider: its model id is checked where the
 * request has one, the effort is not looked for in it, and a served model of another name is recorded (served.models)
 * and not refused. On either path the prompt-cache mark is set on the anthropic-messages wire format only (other formats
 * cache by themselves).
 * studio: the scene the request lists (the Studio's, motion-run.mjs). The manual's parts told on use (told.manualParts) that
 * it or the kept motion has are told after the request, once (prompt.parts, record.parts with at "request"); the others in
 * the answer to the first call that has them (at: that call's n). reshape() may answer null: the Studio told no change
 * since its last answer, the shapes stay (reshape.unchanged).
 * compileTool(options): the motion tool the model calls (required): the kernel's, bin/agent/human-kernel-motion.mjs
 * kernelCompileTool (its call, prepare and setShapes answer promises). Without it runScene throws.
 * onCall(entry): after each motion call, its entry of calls.shots (n, status, ...), as the record keeps it.
 * The report (variant with words): the call that carries it carries missing and install too; the record keeps report,
 * missing and install from that call (fields.via "report call", fields.given; install false keeps the clip out,
 * motion-run.mjs); a field the call left out, and a run that ends on a text with no such call (fields.via "text"), is
 * read from the text's own Missing and Install lines where it has them (told.fieldsOf), else null. Other
 * variants: missing is read from the text's Missing line, as before. counts: run-counts.mjs.
 */
export async function runScene({ name, request, model: modelId = DEFAULT_MODEL, effort = DEFAULT_EFFORT, keepImages = "latest", variant = "base", off = [], images = [], bodies = {}, kept = null, shapes = null, reshape = null, safety = SAFETY, env = process.env, outDir = runFiles(name, { env, prune: true }).outDir, log = () => {}, onCompiled = () => {}, onSceneSent = () => {}, onCall = () => {}, signal = null, inbox = null, writer = null, studio = null, compileTool = null }) {
	const secrets = [env.CLIPROXY_API_KEY, env.CLIPROXY_BASE_URL, ...(writer?.secrets ?? [])].filter(s => typeof s === "string" && s.length > 3);
	const scrub = text => secrets.reduce((t, s) => t.split(s).join("<redacted>"), String(text));
	if (typeof compileTool !== "function") throw new Error("runScene: no motion tool was given (compileTool): the motion tool is the kernel's, bin/agent/human-kernel-motion.mjs kernelCompileTool");
	const { variants } = await toldRead("told.variants");
	if (!variants.includes(variant)) throw new Error(`variant: want one of ${variants.join(", ")}, got ${variant}`);
	if (!Array.isArray(images) || images.length > MAX_IMAGES || images.some(i => typeof i?.data !== "string" || !i.data || typeof i?.mimeType !== "string")) throw new Error(`images: want at most ${MAX_IMAGES} of { data: <base64>, mimeType }`);
	// the balance assist's sentence follows the switch of this process, as the JS engine's prompt read it
	const figure = figureOf(env), prompt = await toldRead("told.prompt", { variant, off, body: lookBody(figure), look: figure, assist: process.env.LOWVIS_BALANCE_ASSIST === "1" });
	const SYSTEM_PROMPT = prompt.text, feature = prompt.features, PARAMETERS = motionParameters(feature);
	// the manual's parts the listed scene or the kept motion already has: told after the request, once
	const both = (a, b) => [...(Array.isArray(a) ? a : []), ...(Array.isArray(b) ? b : [])];
	const parts = await toldRead("told.manualParts", { scene: { characters: both(studio?.characters, kept?.scene?.characters), props: both(studio?.props, kept?.scene?.props) }, spec: kept?.spec ?? null, bodies: bodies ?? null, variant, off });
	const started = parts.names, detail = parts.lines;
	const prompted = detail.length ? `${request}\n\nThe manual's detail of the words your scene or your last motion has (said once):\n${detail.join("\n")}` : request;
	const record = { name, request, images: images.length, variant, off, ...(lookBody(figure) === 1 ? {} : { body: lookBody(figure) }), asked: { model: modelId, effort }, ...(writer ? { writer: { provider: writer.provider, via: writer.via, ...(writer.refused ? { refused: writer.refused } : {}) } } : {}), startedAt: new Date().toISOString(), prompt: { systemChars: SYSTEM_PROMPT.length, toolChars: MOTION_DESCRIPTION.length + JSON.stringify(PARAMETERS).length, sections: prompt.sections, requestChars: prompted.length, detailChars: prompted.length - request.length }, keepImages, safety: { ...safety, hit: null }, infraError: null };
	mkdirSync(outDir, { recursive: true });
	const save = () => { writeFileSync(join(outDir, "run.json"), scrub(JSON.stringify(record, null, "\t"))); if (record.infraError) writeFileSync(join(outDir, `infra-error-${record.startedAt.replace(/[:.]/g, "-")}.json`), scrub(JSON.stringify(record, null, "\t"))); return record; };

	let resolved;
	try {
		if (writer && writer.model?.id !== modelId) throw new Error(`the writer's model is ${writer.model?.id}, not the asked ${modelId}`);
		resolved = writer ? { models: writer.models, model: writer.model, entry: `the ${writer.provider} sign-in` } : await resolveModel(modelId, env);
		if (ai.clampThinkingLevel(resolved.model, effort) !== effort) throw new Error(`the model ${modelId} does not take the effort ${effort}`);
	} catch (error) {
		record.infraError = { at: "setup", message: scrub(error?.message ?? error) };
		return save();
	}
	const { models, model, entry } = resolved;
	record.modelEntry = entry;
	const strict = !writer && model.api === "anthropic-messages"; // the request's effort is checked (file header)

	const motion = await compileTool({ name, outDir, variant, off, bodies, figure, kept, shapes, partsSaid: started }), t0 = performance.now(), now = () => performance.now() - t0;
	const modelCalls = [], shots = [], transcript = [], byToolCall = new Map(), asked = { ok: 0, failed: 0, unchanged: 0, error: null, ms: 0 }; // asked: the reshape calls and their time (unchanged: answered null, no read)
	let open = null, firstCompileMs = null, sceneSentMs = null, placedMs = null, reported = null, blocked = 0, agent = null;
	const sentScenes = new Set(), pictured = new Set(); // the motion calls whose scene was handed over (onSceneSent); whose result went out with pictures (wireForCache)
	const sceneOut = (block, ended) => {
		if (block?.type !== "toolCall" || block.name !== "motion" || sentScenes.has(block.id) || !block.arguments || typeof block.arguments !== "object") return;
		const keys = Object.keys(block.arguments), at = keys.indexOf("scene");
		if (at < 0 || !(ended || at < keys.length - 1)) return;
		let scene = block.arguments.scene;
		if (typeof scene === "string") try { scene = JSON.parse(scene); } catch { return; }
		if (!scene || typeof scene !== "object" || Array.isArray(scene)) return;
		sentScenes.add(block.id);
		const atMs = round(now());
		sceneSentMs ??= atMs;
		try { onSceneSent({ scene: structuredClone(scene), atMs }); } catch { /* a failing listener never fails the run */ }
	};
	const retrying = createRetryingStream({ ai, models, onAttempt: () => { if (open) open.attempts = (open.attempts ?? 0) + 1; } });
	const fail = message => { record.infraError ??= { at: `model call ${open?.n ?? 0}`, message: scrub(message) }; agent?.abort(); };

	const tool = {
		name: "motion", label: "motion", description: MOTION_DESCRIPTION, parameters: PARAMETERS,
		prepareArguments: args => { // a nested value sent as JSON text is read as JSON
			if (!args || typeof args !== "object") return args;
			const out = { ...args };
			for (const k of ["scene", "spec", "look", "edit"]) if (typeof out[k] === "string") { try { out[k] = JSON.parse(out[k]); } catch { /* the schema check names it */ } }
			return out;
		},
		execute: async (toolCallId, params) => {
			const asking = now();
			reported = null; // a call after one whose report was taken: the run went on (the calls of one message end it only when each carries a taken report), so that report is no longer the run's
			if (reshape) try { const now = await reshape(); if (now === null) asked.unchanged++; else { await motion.setShapes(now); asked.ok++; } } catch (error) { asked.failed++; asked.error = scrub(error?.message ?? error); } // the Studio did not answer: the last shapes stay
			const started = now(), reshapeMs = reshape ? round(started - asking) : undefined;
			asked.ms += reshapeMs ?? 0;
			let r;
			try { r = await motion.call(params ?? {}); } catch (error) { r = { n: motion.state.calls, status: "rejected", error: `harness error: ${error?.message ?? error}`, text: `harness error (not yours): ${error?.message ?? error}`, images: [], files: [], scene: motion.state.scene, spec: motion.state.spec, shown: null, harnessError: true }; }
			const entry = { n: r.n, toolCallId, status: r.status, error: r.error ? scrub(r.error) : undefined, atMs: round(started), ms: round(now() - started), reshapeMs, buildMs: r.buildMs, ...(r.reused ? { reused: r.reused } : {}), renderMs: r.renderMs, ...(r.status === "ok" ? { measureMs: r.measureMs, drawMs: r.drawMs, tellMs: r.tellMs, encodeMs: r.encodeMs, hushed: r.hushed, ...(r.baseline ? { baseline: r.baseline } : {}) } : {}), ...(r.parts?.length ? { parts: r.parts } : {}), images: r.images.length, files: r.files, sent: Object.keys(params ?? {}), edit: r.edit, kept: r.kept, lookAsked: params?.look != null, scene: r.scene, spec: r.spec, shown: r.shown, harnessError: r.harnessError, shapes: (await toldRead("told.shapedIds", { shapes: motion.state.shapes ?? null })).ids, ...(r.status === "ok" ? { rows: { told: (r.told ?? []).filter(t => !t.quiet).length, quiet: (r.told ?? []).filter(t => t.quiet).length, unlisted: r.unlisted ?? 0 }, unchanged: r.unchanged ?? null, ...(r.sinceKept ? { sinceKept: r.sinceKept } : {}) } : {}), text: scrub(r.text) };
			shots.push(entry); byToolCall.set(toolCallId, entry);
			if (r.status === "ok") firstCompileMs ??= round(now());
			const line = `  motion ${r.n}: ${r.status}${r.error ? ` (${scrub(r.error).slice(0, 120)})` : `, ${r.reused ? `reused motion ${r.reused}` : `build ${r.buildMs} ms`}, render ${r.renderMs} ms, ${r.images.length} image(s)`}${r.kept && r.status === "ok" ? `, kept-spec${r.edit ? ` edit ${r.edit.replaced} replaced, ${r.edit.added} added, ${r.edit.removed} removed` : ""}` : ""}`;
			log(line);
			try { onCall(entry, line.trim()); } catch { /* a failing listener never fails the run */ }
			if (r.status === "ok") try { onCompiled({ n: r.n, scene: motion.state.last.scene, spec: motion.state.last.spec, clip: motion.clipFile, told: (r.told ?? []).map(t => t.line) }); } catch { /* a failing listener never fails the run */ }
			if (r.status === "placed") { placedMs ??= round(now()); try { onCompiled({ n: r.n, scene: r.scene, spec: {}, clip: motion.clipFile, told: [], placed: true }); } catch { /* a failing listener never fails the run */ } }
			// the report rode on this compile: the run ends with it, and with the fields of its call
			if (r.report) reported = { n: r.n, text: scrub(r.report), missing: typeof params?.missing === "string" && params.missing.trim() ? scrub(params.missing.trim()) : null, install: typeof params?.install === "boolean" ? params.install : null };
			return { content: [{ type: "text", text: r.text }, ...r.images.map(i => ({ type: "image", data: i.data, mimeType: i.mimeType }))], details: { n: r.n, status: r.status }, ...(r.report ? { terminate: true } : {}) };
		},
	};

	agent = new Agent({
		initialState: { systemPrompt: SYSTEM_PROMPT, model, thinkingLevel: effort, tools: [tool] },
		streamFn: (m, context, options) => { open = { n: modelCalls.length + 1, atMs: round(now()) }; modelCalls.push(open); reported = null; return retrying(m, context, options); }, // a model call after a taken report: the run went on
		transformContext: async messages => keepImages === "latest" ? latestImagesOnly(messages) : messages,
		onPayload: payload => {
			// through a sign-in, and on another wire format, the request is the provider layer's (where the effort sits differs
			// by provider): its model id only, where it has one
			const sent = strict ? { model: payload?.model, effort: payload?.output_config?.effort ?? null, thinking: payload?.thinking?.type ?? null } : { model: payload?.model ?? null };
			if (open) open.sent = sent;
			if (strict ? sent.model !== modelId || sent.effort !== effort : sent.model !== null && sent.model !== modelId) { fail(strict ? `the request would carry model ${sent.model} at effort ${sent.effort}, not the asked ${modelId} at ${effort}` : `the request would carry model ${sent.model}, not the asked ${modelId}`); throw new Error("lowvis harness: the request does not carry the asked model and effort"); }
			return model.api === "anthropic-messages" ? wireForCache(payload, pictured, keepImages === "latest") : undefined;
		},
		onProviderStreamEvent: event => {
			if (event?.type !== "message_start" || !open) return;
			open.served = event.message?.model ?? null;
			// a sign-in's provider may name the model it serves in its own way: recorded, and the answer says it (motion-run.mjs)
			if (!writer && open.served && !String(open.served).startsWith(modelId)) fail(`the provider served ${open.served}, not the asked ${modelId}`);
		},
		beforeToolCall: async () => {
			if (motion.state.calls < safety.shots) return undefined;
			record.safety.hit ??= "shots";
			return { block: true, reason: "The harness stops this run here: no more motion calls. Write your report now.", terminate: ++blocked > 1 };
		},
		toolExecution: "sequential", sessionId: `lowvis-pi-${name}-${Date.now()}`, identity: { attribution: null },
	});
	inbox?.attach(agent);
	agent.subscribe(event => {
		// the kept motion's baseline (the tool's prepare), compiled once the answer to the first model call has begun:
		// the request has left and the model writes meanwhile (before that, the compile would hold the request back)
		if (event.type === "message_start" && event.message?.role === "assistant" && open?.n === 1) setImmediate(async () => { try { await motion.prepare(); } catch { /* compiled at the first call that changes it, as before */ } });
		if (event.type === "message_update" && /^toolcall_(delta|end)$/.test(event.assistantMessageEvent?.type ?? "")) sceneOut(event.message?.content?.[event.assistantMessageEvent.contentIndex], event.assistantMessageEvent.type === "toolcall_end");
		if (event.type === "message_end" && event.message.role === "assistant") {
			const msg = event.message, u = msg.usage ?? {}, text = msg.content.filter(c => c.type === "text").map(c => c.text).join("\n").trim();
			const call = open ?? {};
			Object.assign(call, { ms: round(now() - (call.atMs ?? 0)), stopReason: msg.stopReason, input: u.input ?? 0, cacheRead: u.cacheRead ?? 0, cacheWrite: u.cacheWrite ?? 0, cacheWrite1h: u.cacheWrite1h ?? 0, output: u.output ?? 0 });
			call.context = call.input + call.cacheRead + call.cacheWrite;
			if (msg.responseModel) call.served = msg.responseModel;
			transcript.push({ modelCall: call.n, text, thinkingChars: msg.content.filter(c => c.type === "thinking").reduce((n, c) => n + (c.thinking?.length ?? 0), 0), shots: msg.content.filter(c => c.type === "toolCall").map(c => ({ toolCallId: c.id, arguments: c.arguments })) });
			if (msg.stopReason === "error") fail(msg.errorMessage ?? "the model call failed");
			log(`model call ${call.n}: ${(call.ms / 1000).toFixed(1)} s, ${msg.stopReason}, context ${call.context}, out ${call.output}${text ? `, text ${text.length} chars` : ""}`);
			open = null;
		}
		// A stopped run (the caller's signal, the time limit): pi 1.6 ends each remaining call of the message as "Operation
		// aborted" without running it. That is no refusal of the model's arguments, so it is no call of the record.
		if (event.type === "tool_execution_end" && event.isError && !byToolCall.has(event.toolCallId) && !agent.signal?.aborted) { // refused before motion ran: the arguments did not fit the schema, or the safety stop
			const text = scrub((event.result?.content ?? []).filter(c => c.type === "text").map(c => c.text).join(" "));
			const isBlock = record.safety.hit === "shots" && motion.state.calls >= safety.shots;
			shots.push({ n: null, toolCallId: event.toolCallId, status: isBlock ? "blocked" : "rejected", error: text, atMs: round(now()), ms: 0, images: 0, files: [], sent: [], scene: motion.state.scene, spec: motion.state.spec, shown: null, text });
			log(`  motion call refused before it ran: ${text.slice(0, 160)}`);
		}
	});

	const timer = setTimeout(() => { record.safety.hit ??= "time"; agent.abort(); }, safety.ms);
	const stop = () => agent.abort(); // the caller's signal (a Studio turn the user stopped) ends the run like the time limit does
	signal?.addEventListener("abort", stop, { once: true });
	try { if (!signal?.aborted) await (images.length ? agent.prompt(prompted, images.map(i => ({ type: "image", data: i.data, mimeType: i.mimeType }))) : agent.prompt(prompted)); } catch (error) { fail(error?.message ?? error); } finally { clearTimeout(timer); signal?.removeEventListener("abort", stop); inbox?.close(); }

	await motion.close?.();
	const wallMs = round(now()), sum = k => modelCalls.reduce((n, c) => n + (c[k] ?? 0), 0), contexts = modelCalls.map(c => c.context ?? 0).filter(Boolean);
	const last = transcript.at(-1), finished = reported || (last && modelCalls.at(-1)?.stopReason === "stop"), finalText = reported?.text ?? (finished ? last.text : null);
	const calls = shots.map((s, i) => ({ ...s, n: s.n ?? `after ${shots[i - 1]?.n ?? 0}` }));
	const fields = await toldRead("told.fieldsOf", { words: !!feature.words, reported: reported ?? null, text: finalText ?? null });
	Object.assign(record, {
		finished: Boolean(finished) && !record.infraError, endedBy: record.infraError ? "infrastructure error" : record.safety.hit ? `safety limit (${record.safety.hit})` : reported ? `the model's report on motion ${reported.n}` : finished ? "the model's report" : `stop reason ${modelCalls.at(-1)?.stopReason ?? "none"}`,
		served: { models: [...new Set(modelCalls.map(c => c.served).filter(Boolean))], effort: null, effortNote: strict ? "the response does not expose the effort; the request carried the asked one" : "the response does not expose the effort; the provider layer placed the asked one in the request, unchecked here", sent: modelCalls[0]?.sent ?? null },
		wallMs, firstCompileMs, sceneSentMs, ...(placedMs !== null ? { placedMs } : {}), ...(reported ? { reportedOn: reported.n } : {}), retries: modelCalls.reduce((n, c) => n + Math.max(0, (c.attempts ?? 1) - 1), 0), modelCalls: modelCalls.length, shots: shots.length, compiles: motion.state.compiles,
		modelMs: sum("ms"), toolMs: shots.reduce((n, s) => n + s.ms, 0),
		tokens: { inputFresh: sum("input"), cacheRead: sum("cacheRead"), cacheWrite: sum("cacheWrite"), cacheWrite1h: sum("cacheWrite1h"), output: sum("output") },
		context: { perCall: modelCalls.map(c => c.context ?? 0), average: contexts.length ? round(contexts.reduce((a, b) => a + b, 0) / contexts.length) : 0, max: Math.max(0, ...contexts) },
		unnecessary: auditCalls(calls), parts: [...started.map(name => ({ name, at: "request" })), ...motion.state.parts],
		final: motion.state.last ? { scene: motion.state.last.scene, spec: motion.state.last.spec, specChars: JSON.stringify(motion.state.last.spec).length, sceneChars: JSON.stringify(motion.state.last.scene).length, frames: motion.state.last.frames, buildMs: motion.state.last.buildMs, checks: motion.state.last.rows.map(({ key, label, value, unit, frame, who, note }) => ({ key, label, value: Math.round(value * 100) / 100, unit, frame, who, note })), clip: motion.clipFile } : null,
		design: transcript[0]?.text || null, report: finalText, ...fields, // design: the first message's text, for the record's readers (no writer is handed it, motion-left.mjs)
		calls: { model: modelCalls, shots: calls }, transcript, ...(reshape ? { reshape: asked } : {}),
	});
	record.counts = countsOf(record);
	return save();
}
