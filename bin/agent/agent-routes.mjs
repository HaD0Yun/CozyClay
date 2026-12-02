import { AsyncLocalStorage } from "node:async_hooks";
import { randomBytes, randomUUID } from "node:crypto";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";
import * as defaultAuth from "../codex-auth.mjs";
import { liveHubPort, publishLiveEndpoint, removeLiveEndpoint } from "../live-endpoint.mjs";
import { createCodexClient } from "./codex-client.mjs";
import { createAgentTools, SYSTEM_PROMPT, pickWorkspace } from "./agent-tools.mjs";

import { createVideoAdapters, validateFalVideoRequest } from "./video-adapters.mjs";
import { createSessionStore, transcriptFromHistory } from "./session-store.mjs";
import { handleRewind, markTurn, sceneEpoch, takeEditNote, withLastTurnId } from "./session-rewind.mjs";
import { createAgentRunner } from "./agent-runner.mjs";
import { createProviderRoutes } from "./provider-routes.mjs";
import { studioTransaction } from "./studio-turn-transaction.mjs";
import { createStudioEvents } from "./studio-events.mjs";
import { agentFailureCode, failureCodeOf, frameCodeOf } from "./agent-failure-codes.mjs";
import { agentToolCategory, appliedCanvasResult, createTurnTelemetry } from "./turn-telemetry.mjs";

// Values the codex backend accepts for reasoning.effort (its own 400 lists them).
export const REASONING_EFFORTS = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"];

const json = (res, status, value) => {
	res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
	res.end(JSON.stringify(value));
};

function allowAgentOrigin(req, port) {
	return [`http://127.0.0.1:${port}`, `http://${"local" + "host"}:${port}`].includes(req.headers.origin)
		|| (req.headers.origin === undefined && req.method === "GET"
			&& [`127.0.0.1:${port}`, `localhost:${port}`].includes(req.headers.host));
}

// Two 1920x1080 PNG data URLs (frame + reference) fit comfortably in this.
const IMAGE_BODY_LIMIT = 24 * 1024 * 1024;
// The sizes gpt-image-2 accepts; omitted means the backend's own choice.
const IMAGE_SIZES = ["auto", "1024x1024", "1536x1024", "1024x1536"];

// Attached scene references (#167): identity sheets and the environment
// reference. Capped because every one of them is another full image the
// backend has to read, and a shot with seven of them is a prompt nobody wrote.
const IMAGE_REFERENCES_MAX = 6;

// Pictures pasted or dropped into the composer (#367) ride in the turn body,
// so the chat routes need room for them. Everything else about the small chat
// limit stays: this is exactly four attachments of the size the turn envelope
// admits, plus the envelope itself.
const ATTACHMENTS_MAX = 4;
const ATTACHMENT_MAX_CHARS = 6_000_000;
const TURN_BODY_LIMIT = ATTACHMENTS_MAX * ATTACHMENT_MAX_CHARS + 64 * 1024;
// A bare turn ({ tools: "none" }, host capability "agent-bare-turn"): a host that brings its own canvas and rules in
// the turn's text asks for a model with no Workflow tools and this short prompt instead of SYSTEM_PROMPT, so the model
// never calls an editor tool that cannot answer there. Its runner is kept apart from the session's normal one.
export const HOST_TURN_PROMPT = "You answer in a chat of an app that hosts the CozyClay Studio. Each message holds a block from that app that says what it can do and how to answer. You have no tools in this chat: answer in text only, as that block describes.";
// The saved history as a bare turn reads it: calls of tools and their results (from turns that had tools) are left
// out, since a request that holds tool calls must also name tools. The history kept on disk is not changed.
function withoutToolCalls(store) {
	const strip = (history) => (Array.isArray(history) ? history : []).flatMap((message) => {
		if (message?.role === "toolResult") return [];
		if (message?.role !== "assistant" || !Array.isArray(message.content)) return [message];
		const content = message.content.filter((part) => part?.type !== "toolCall");
		return content.length ? [{ ...message, content }] : [];
	});
	return { ...store, read: (id) => { const saved = store.read(id); return saved ? { ...saved, history: strip(saved.history) } : saved; } };
}

// How long GET /agent/turn/<id>/supervisor holds a request for a review that
// is still running before it answers 204 (#728).
const SUPERVISOR_WAIT_MS = 180_000;

/** Reject anything that is not a short list of inline {dataUrl, name?} images.
 * The Studio envelope validates its own copy; this is the legacy body's. */
function validAttachments(attachments) {
	if (attachments === undefined) return true;
	if (!Array.isArray(attachments) || !attachments.length || attachments.length > ATTACHMENTS_MAX) return false;
	return attachments.every((entry) => entry && typeof entry === "object" && !Array.isArray(entry)
		&& typeof entry.dataUrl === "string" && entry.dataUrl.length <= ATTACHMENT_MAX_CHARS && /^data:image\/(png|jpeg|webp);base64,/.test(entry.dataUrl)
		&& (entry.name === undefined || (typeof entry.name === "string" && entry.name.length <= 120)));
}

/** Reject anything that is not a list of {role, name?, dataUrl} inline images. */
function validReferences(references) {
	if (references === undefined) return true;
	if (!Array.isArray(references) || references.length > IMAGE_REFERENCES_MAX) return false;
	return references.every((entry) => entry && typeof entry === "object" && !Array.isArray(entry)
		&& typeof entry.role === "string" && entry.role
		&& (entry.name === undefined || typeof entry.name === "string")
		&& typeof entry.dataUrl === "string" && entry.dataUrl.startsWith("data:image/"));
}

/**
 * What the attached pictures MEAN, in the order they are attached. Without
 * this the backend sees a pile of images and guesses; with it the clay frame
 * owns the geometry, each character sheet owns one performer's look and the
 * environment reference owns the location.
 */
export const FRAME_COMPOSITION_GUIDANCE = "Use the first image (a clay blocking frame) as the layout: keep its composition and camera angle, and keep the pose but make it look natural. Render it as:";

export function referenceGuidance(references = []) {
	const list = Array.isArray(references) ? references : [];
	if (!list.length) return "";
	const lines = ["Geometry, camera and blocking come from the first image (the clay frame)."];
	for (const entry of list) {
		if (entry.role === "character") {
			lines.push(`Character ${entry.name || "reference"}: match the identity, face, hair and wardrobe from the attached character sheet.`);
		} else if (entry.role === "environment") {
			lines.push("Environment: take the location look, materials, palette and lighting from the attached environment reference.");
		} else if (entry.role === "reference") {
			lines.push(`Reference ${entry.name || "image"}: use it for the look the prompt asks for (subject, wardrobe, style); keep the exact pose, body position and camera framing of the first image.`);
		}
	}
	return `\n${lines.join("\n")}`;
}

async function readBody(req, limit = 64 * 1024) {
	let text = "";
	for await (const chunk of req) {
		text += chunk;
		if (Buffer.byteLength(text) > limit) throw new Error("Request too large.");
	}
	return JSON.parse(text || "{}");
}

function quotaEvent(codex, headers) {
	const quota = codex.parseQuotaHeaders(headers);
	let resetAt = quota.primary.resetAt;
	if (resetAt && /^\d+(\.\d+)?$/.test(String(resetAt))) resetAt = Number(resetAt) * 1000;
	if (!resetAt && quota.primary.resetAfterSeconds !== undefined) resetAt = Date.now() + quota.primary.resetAfterSeconds * 1000;
	return {
		type: "quota", plan: quota.planType ?? null,
		primary: { usedPercent: quota.primary.usedPercent ?? null, windowMinutes: quota.primary.windowMinutes ?? null, resetAt: resetAt ?? null },
		credits: { has: quota.credits.hasCredits },
	};
}

// Backend errors may echo credentials or image inputs, so their bodies are
// never forwarded. Only a structured message survives, redacted and clipped to
// one line — without it neither the log nor the panel can say why a turn died.
const UPSTREAM_DETAIL_MAX = 200;
export function sanitizeUpstreamDetail(body) {
	let message;
	try {
		const parsed = JSON.parse(body);
		const candidate = parsed?.error?.message ?? parsed?.error ?? parsed?.message ?? parsed?.detail;
		message = typeof candidate === "string" ? candidate : null;
	} catch { return null; }
	if (!message) return null;
	const cleaned = message
		.replace(/data:[^\s"']+/gi, "[image]")
		.replace(/\b(?:AIza[\w-]{20,}|(?:sk-or-|sk-ant-|sk-|Bearer\s+|eyJ)[\w.\-+/=]+)/gi, "[redacted]")
		.replace(/\s+/g, " ")
		.trim();
	if (!cleaned) return null;
	return cleaned.length > UPSTREAM_DETAIL_MAX ? `${cleaned.slice(0, UPSTREAM_DETAIL_MAX - 1)}\u2026` : cleaned;
}

function errorInfo(error, quota) {
	const status = Number.isInteger(error?.status) ? error.status : null;
	const detail = typeof error?.detail === "string" && error.detail ? error.detail : null;
	// The status and the backend's own sanitized words are the only things that
	// can tell an author WHY the turn died; a generic sentence cannot.
	const explain = (message) => ({
		message: status === null ? message : `${status} \u2014 ${detail || message}`,
		...(status === null ? {} : { status }),
		...(detail ? { detail } : {}),
	});
	if (error?.status === 401 || error?.code === "unauthorized") return { code: "auth", ...explain("Authentication required. Sign in again.") };
	if (error?.status === 429) return { code: "rate_limit", ...explain("Rate limit exceeded."), resetAt: quota?.primary.resetAt ?? null };
	if (error?.code === "entitlement") return { code: "entitlement", ...explain("This account cannot generate images.") };
	if (error?.code === "overloaded") return { code: "overloaded", ...explain("The model service is overloaded right now. Try again in a moment.") };
	if (error?.code === "server_error") return { code: "overloaded", ...explain("The model service hit an internal error. Try again in a moment.") };
	return { code: frameCodeOf(error), ...explain("The model or live editor could not complete this turn.") };
}

/** Use the existing client and its request queue, retaining failure headers that
 * the client otherwise discards. A 429 belongs to the panel's paused state, not
 * the client's unbounded retry loop (which cannot be interrupted during sleep). */
function defaultClient(auth, requestContext) {
	return createCodexClient({
		getAccessToken: auth.getAccessToken, getAccountId: auth.getAccountId, originator: "cozyclay",
		fetch: async (url, init) => {
			const response = await fetch(url, init);
			requestContext.getStore()?.(response.headers);
			if (response.ok) return response;
			const detail = await response.text();
			const error = Object.assign(new Error("Codex backend request failed."), { status: response.status, headers: response.headers, detail: sanitizeUpstreamDetail(detail) });
			if (url.includes("/images/") && /entitlement|plan/i.test(detail)) error.code = "entitlement";
			throw error;
		},
	});
}

// The launcher and the dev runner both own a hub of their own; the endpoint
// file names which one a controller has reached.
const liveHubOwner = () => process.env.COZYCLAY_LIVE_OWNER
	|| (basename(process.argv[1] ?? "") === "dev-full.mjs" ? "dev-full" : "cozyclay");

/** The two live-tool modules. A source checkout resolves them from the
 * repository, where mcp/ has its own node_modules. The published package
 * ships mcp/ without zod, three or ws, so the launcher passes an `mcpRuntime`
 * whose ensure() installs the staged runtime (bin/mcp-runtime.mjs) once per
 * version and the modules are imported from that root instead (#576). */
async function liveToolsModules(mcpRuntime) {
	if (!mcpRuntime) return Promise.all([import("../../mcp/tool-handlers.mjs"), import("../../mcp/live-hub.mjs")]);
	const root = await mcpRuntime.ensure();
	const staged = (file) => pathToFileURL(join(root, "mcp", file)).href;
	return Promise.all([import(staged("tool-handlers.mjs")), import(staged("live-hub.mjs"))]);
}

/** Start the optional registry/live dependencies without making signed-out
 * startup depend on an MCP dependency install. Failures remain visible on use. */
function liveToolsRuntime(mcpRuntime) {
	return liveToolsModules(mcpRuntime).then(async ([registry, { startLiveHub }]) => {
		const owner = liveHubOwner();
		const token = randomBytes(32).toString("hex");
		const livePort = liveHubPort();
		const liveHub = await startLiveHub(livePort, { token, owner });
		// EADDRINUSE comes back as null: another CozyClay (or its dev server) owns
		// the port, and the Studio page is built to connect to that port, so the
		// pane would answer every turn with a misleading capability error.
		if (!liveHub) console.error(`cozyclay: live hub port ${livePort} is already in use (another CozyClay or its dev server?); the Agent pane cannot drive this Studio until that port is free.`);
		registry.setLiveHub(liveHub);
		const handlers = registry.createToolHandlers().map((tool) => ({
			...tool,
			handler: async (args, { workspaceHandle } = {}) => {
				const parsed = Object.fromEntries(Object.entries(tool.inputSchema).map(([key, schema]) => [key, schema.parse(args[key])]));
				const run = (handle) => registry.liveWorkspace.run(handle, () => tool.handler(parsed));
				return liveHub?.connected ? liveHub.runExclusive(tool.name, workspaceHandle, run) : run(workspaceHandle);
			},
		}));
		if (liveHub) {
			// A controller runs the same per-workspace wrapper the panel's own tools
			// run, so registry state stays serialized across both surfaces.
			liveHub.serveTool = (name, args, workspaceHandle) => {
				const tool = handlers.find((entry) => entry.name === name);
				if (!tool) throw Object.assign(new Error(`Unknown live tool "${name}".`), { code: "UNKNOWN_TOOL" });
				return tool.handler(args ?? {}, { workspaceHandle });
			};
			publishLiveEndpoint({ port: liveHub.port, token, owner });
			liveHub.server?.once("close", () => removeLiveEndpoint(liveHub.port));
		}
		return { liveHub, handlers, hubPortBusy: !liveHub ? livePort : null };
	}).catch((error) => {
		// The pane answers CAPABILITY_MISSING on use; the reason belongs on the
		// launcher's terminal rather than nowhere.
		console.error(`cozyclay: Studio live tools unavailable: ${error?.message ?? error}`);
		for (const line of error?.lines ?? []) console.error(`cozyclay: ${line}`);
		return { error };
	});
}

// `supervisor` (#728) defaults off only under an injected scripted provider:
// a test's script is an exact queue of replies, and a review would take one
// meant for a later turn. The real sidecar never injects one.
export function createAgentHandler({ auth = defaultAuth, codex, models, codexBaseUrl, cliproxyBaseUrl, env, fauxProvider, handlers, liveHub, mcpRuntime, port, studioRuntime, clock = Date.now, setIntervalImpl = setInterval, clearIntervalImpl = clearInterval, sessionStore: injectedSessionStore, supervisor = !fauxProvider, studioTasks = () => process.env.COZYCLAY_STUDIO_TASKS === "on", taskLimits, motionModel } = {}) {
	const requestContext = new AsyncLocalStorage();
	codex ||= defaultClient(auth, requestContext);
	const runtime = handlers !== undefined || liveHub !== undefined ? Promise.resolve({ handlers: handlers ?? [], liveHub }) : liveToolsRuntime(mcpRuntime);
	const renderGuidance = async (environment) => {
		try {
			const { handlers: tools, liveHub: hub } = await runtime;
			const tool = tools.find((entry) => entry.name === "render_prompt");
			if (!tool || !hub?.connected) return "";
			const workspaceHandle = pickWorkspace(hub);
			const result = await tool.handler({ mode: "image", environment }, { workspaceHandle });
			if (result?.isError) return "";
			const text = typeof result === "string" ? result : (result?.content ?? []).filter((part) => part.type === "text").map((part) => part.text).join("\n");
			return text ? `\n${text}` : "";
		} catch { return ""; }
	};
	const sessions = new Map();
	const workflowRunners = new Map();
	const studioRunners = new Map();
	let workflowModels = models;
	let workflowModelsPromise = models ? Promise.resolve(models) : null;
	const ensureWorkflowModels = async () => {
		const pending = workflowModelsPromise ??= import("./providers.mjs").then(({ createModels }) => createModels({ auth, codexBaseUrl, cliproxyBaseUrl, env }));
		try { return await pending; }
		catch (error) {
			// A retired build must not clear a newer identity's initialization.
			if (workflowModelsPromise === pending) workflowModelsPromise = null;
			throw error;
		}
	};
	const hasAnyCredential = async () => {
		try { if (await auth.getAccessToken()) return true; } catch { /* an unavailable ChatGPT token is not a credential */ }
		const registry = await ensureWorkflowModels();
		if (typeof registry?.getAuth !== "function") return false;
		// the curated providers and any other one a pi login stored a credential for (#pi-login)
		const [{ PROVIDERS }, { readCredentials }] = await Promise.all([import("./providers.mjs"), import("./provider-keys.mjs")]);
		for (const id of new Set([...PROVIDERS.map((provider) => provider.id), ...Object.keys(readCredentials())])) {
			try { if (await registry.getAuth(id)) return true; } catch { /* one broken provider does not break the gate */ }
		}
		return false;
	};
	// Tests hand in a store of their own; only the real sidecar writes the
	// author's config dir (#375).
	const sessionStore = injectedSessionStore ?? createSessionStore();
	const studioSessions = new Map(), edits = new Map(); // edits: a conversation whose last message was just edited -> { revision, epoch } (session-rewind.mjs)
	const studioEvents = new Map();
	// The state changes delivered to the sessions they concern (studio-events.mjs): the editors' event frames, as the hub receives them.
	const changes = createStudioEvents();
	// The hub calls onEvent inside its frame handler, unguarded: this receiver never throws there; close() gives the slot back.
	let leaveHub = null; void runtime.then(deps => { const hub = deps?.liveHub || liveHub; if (!hub || hub.onEvent) return; const onEvent = event => { try { changes.publish({ name: event.name, payload: event.payload, workspaceId: event.workspaceId }); } catch { /* left out */ } }; hub.onEvent = onEvent; leaveHub = () => { if (hub.onEvent === onEvent) hub.onEvent = null; }; }, () => {});
	const studioOwnerTokens = new Map();
	const parseCookies = req => Object.fromEntries(String(req.headers.cookie || "").split(";").map(part => part.trim().split("=")).filter(([key, value]) => key && value).map(([key, value]) => [key, decodeURIComponent(value)]));
	// A running turn keeps its session, and so does a coordinator whose tasks have not all ended (studio-task-routes.mjs busy).
	const idle = (id, session) => !(session.activeTurnId && session.controller && !session.controller.signal.aborted) && !taskRouter?.busy(id);
	// A stale session lets go of what only it used: its turns' event records, its model runner (the transcript with every
	// picture; a later turn opens a new one from the session file), and a coordinator's board and feed (studio-task-routes.mjs).
	const retire = (id, session) => {
		studioSessions.delete(id); studioOwnerTokens.delete(id); for (const turn of session.turns.keys()) studioEvents.delete(turn);
		void studioRunners.get(id)?.close?.(); studioRunners.delete(id); taskRouter?.retire(id);
	};
	const pruneStudioSessions = () => {
		const now = clock();
		for (const [id, session] of studioSessions) if (idle(id, session) && now - session.updatedAt > 600_000) retire(id, session);
		const retired = [...studioSessions.entries()].filter(([id, session]) => idle(id, session)).sort((a, b) => a[1].updatedAt - b[1].updatedAt);
		while (studioSessions.size > 256 && retired.length) retire(...retired.shift());
	};
	const studioOwner = (req, sessionId, create = false) => {
		pruneStudioSessions();
		const cookies = parseCookies(req), supplied = cookies.studio_owner;
		let owner = studioOwnerTokens.get(sessionId);
		// one owner per browser: a new session adopts the token the browser holds (its cookie, shared by every tab and Studio on the host)
		if (!owner && create) { owner = /^[0-9a-f]{48}$/.test(supplied ?? "") ? supplied : randomBytes(24).toString("hex"); studioOwnerTokens.set(sessionId, owner); return owner; }
		if (!owner || supplied !== owner) throw Object.assign(new Error("Studio session owner mismatch."), { code: "AUTH_REQUIRED" });
		return owner;
	};
	const emitStudioEvent = (turnId, event) => {
		// The supervisor note lands after the turn ended (#728): it joins the turn's
		// record, terminal or not, but never resurrects one that was retired.
		if (event.type === "supervisor" && !studioEvents.has(turnId)) return;
		const record = studioEvents.get(turnId) || { next: 0, events: [], listeners: new Set(), terminal: false };
		// Execution telemetry is advisory and is validated key-by-key in the
		// browser: it carries no replay cursor, is never retained for a resume,
		// and a reconnect simply misses the frames it was not there for.
		if (["execution_telemetry", "execution_tool_started"].includes(event.type)) {
			studioEvents.set(turnId, record);
			for (const listener of [...record.listeners]) listener(event);
			return;
		}
		const value = { ...event, eventSeq: ++record.next };
		record.next = value.eventSeq;
		const previous = record.events.at(-1);
		if (value.type === "job.progress" && previous?.type === "job.progress" && previous.jobId === value.jobId) record.events[record.events.length - 1] = value;
		// The panel's live frames (turn-frames.mjs, a script's nested calls, a call's sculpt sketch) keep one replay slot per run of them.
		else if (value.type === "thinking.delta" && previous?.type === "thinking.delta") record.events[record.events.length - 1] = { ...value, text: previous.text + value.text };
		else if (["tool.progress", "sculpt.sketch"].includes(value.type) && previous?.type === value.type && previous.callId === value.callId) record.events[record.events.length - 1] = value;
		else record.events.push(value);
		if (record.events.length > 256) record.events.splice(0, record.events.length - 256);
		if (["done", "error", "receipt"].includes(value.type)) record.terminal = true;
		studioEvents.set(turnId, record); for (const listener of [...record.listeners]) listener(value);
	};
	// A sign-out, another account, or a provider key or server address that changed: the registry and every runner on it go.
	const resetRegistry = () => {
		for (const session of sessions.values()) session.controller?.abort();
		for (const session of studioSessions.values()) session.controller?.abort();
		for (const runner of [...workflowRunners.values(), ...studioRunners.values()]) void runner.close?.();
		workflowRunners.clear(); studioRunners.clear();
		workflowModels = models;
		workflowModelsPromise = models ? Promise.resolve(models) : null;
		sessions.clear(); studioSessions.clear(); studioEvents.clear(); studioOwnerTokens.clear();
	};
	const unsubscribe = auth.onAuthChange?.(({ kind }) => { if (kind === "signed_out" || kind === "replaced") resetRegistry(); });
	const providerRoutes = createProviderRoutes({ auth, getModels: ensureWorkflowModels, onChange: resetRegistry, json, readBody });

	const studioIdentity = host => Object.fromEntries(["workspaceId", "documentEpoch", "sceneId", "sceneEpoch"].map(key => [key, host[key]]));
	const writeStudioStream = (res, record, after = 0) => {
		res.writeHead(200, { "content-type": "text/event-stream; charset=utf-8", "cache-control": "no-cache", connection: "keep-alive" }); res.flushHeaders?.();
		let cursor = after; const send = event => {
			if (res.destroyed || res.writableEnded) return;
			if (event.eventSeq === undefined) { res.write(`data: ${JSON.stringify(event)}\n\n`); return; }
			if (event.eventSeq > cursor) { cursor = event.eventSeq; res.write(`data: ${JSON.stringify(event)}\n\n`); }
		};
		const listener = event => { send(event); if (event.type === "done" && !res.writableEnded) res.end(); }; record.listeners.add(listener); for (const event of record.events) send(event);
		if (record.terminal) { record.listeners.delete(listener); res.end(); return () => {}; }
		const heartbeat = setIntervalImpl(() => { clock(); if (!res.writableEnded && !res.destroyed) res.write(": heartbeat\n\n"); }, 15_000);
		const close = () => { clearIntervalImpl(heartbeat); record.listeners.delete(listener); };
		res.once("close", close); return close;
	};
	const authoritativeStudioContext = async (value, hub) => {
		if (!hub?.workspaceId || !hub?.command) throw Object.assign(new Error("A connected editor is required."), { code: "LIVE_HUB_UNAVAILABLE" });
		let actualHandle;
		try { actualHandle = hub.resolveWorkspace("studio context", value.context.host.workspaceHandle); }
		catch { throw Object.assign(new Error("The submitted Studio handle is stale or unknown."), { code: "LIVE_HUB_UNAVAILABLE" }); }
		if (hub.workspaceId(actualHandle) !== value.context.host.workspaceId) throw Object.assign(new Error("Studio handle belongs to a different workspace."), { code: "STALE_SCENE" });
		const result = await hub.command("read_studio_context", { host: studioIdentity(value.context.host) }, actualHandle);
		return result?.context ?? result;
	};
	const handleStudioTurn = async (req, res, value, path) => {
		const { StudioProtocolError, validateStudioContextFreshness } = await import("../../src/studio-agent-protocol.js");
		const [{ createStudioTools }, { encodeStudioContext }, { createScriptTool }, { runSupervisor, shouldSupervise }, { createPlanTool }, { reviewedStart, createTurnReview, turnRelations }, { followUpExchange }] = await Promise.all([
			import("./studio-tools.mjs"), import("../../src/studio-agent-context.js"), import("./script-tool.mjs"), import("./supervisor.mjs"), import("./plan-tool.mjs"), import("./studio-review.mjs"), import("./supervisor-followup.mjs"),
		]);
		const hubDeps = await runtime; const hub = hubDeps.liveHub || liveHub;
		if (path === "/agent/stop") {
			const session = studioSessions.get(value.sessionId);
			if (!session || session.owner !== parseCookies(req).studio_owner || !session.turns.has(value.turnId)) throw new StudioProtocolError("AUTH_REQUIRED", "Studio stop is not owned by this session.");
			// Studio turns hold no editor jobs since 3.0 (motion.compile answers
			// synchronously), so a Stop names no job: it aborts the turn and the model lane.
			if (value.jobId) throw new StudioProtocolError("STALE_TARGET", "Stop does not own that motion job.");
			session.controller?.abort();
			await session.modelSession?.abort?.("studio stop");
			json(res, 200, { ok: true, status: "detached" }); return true;
		}
		if (!studioRuntime && !hub && hubDeps.hubPortBusy) throw new StudioProtocolError("CAPABILITY_MISSING", `The Studio live hub could not start: port ${hubDeps.hubPortBusy} is in use by another CozyClay or its dev server. Free that port and relaunch.`);
		if (!studioRuntime && (!hub?.command || !hub?.workspaceId)) throw new StudioProtocolError("CAPABILITY_MISSING", "Studio execution is not installed.");
		if (!value.context.host.workspaceHandle) throw new StudioProtocolError("LIVE_HUB_UNAVAILABLE", "A connected editor handle is required.");
		let session = studioSessions.get(value.sessionId);
		const suppliedOwner = parseCookies(req).studio_owner;
		if (session && suppliedOwner && session.owner !== suppliedOwner) throw new StudioProtocolError("AUTH_REQUIRED", "Studio session owner mismatch.");
		const existing = session?.turns.get(value.turnId);
		if (existing) { session.updatedAt = clock(); writeStudioStream(res, existing, 0); return true; }
		let current;
		try { current = studioRuntime?.readContext ? await studioRuntime.readContext(value.context.host) : await authoritativeStudioContext(value, hub); }
		catch (error) { if (error instanceof StudioProtocolError) throw error; if (error?.code) throw new StudioProtocolError(error.code, error.message); throw new StudioProtocolError("CAPABILITY_MISSING", "The connected editor does not expose authoritative Studio context."); }
		// Task mode: other tasks edit the scene all the time, so a main turn or a task's run is admitted on the host alone (a
		// sibling task's edit between the read and here is expected); the bus's scope admission guards every write.
		const tasked = Boolean(value.main || value.task);
		validateStudioContextFreshness(tasked ? { ...value.context, entities: current.entities, entityPage: current.entityPage, entityIndex: current.entityIndex, revision: current.revision } : value.context, current);
		// The session, and the owner token only this turn's response can hand
		// the browser, exist only once the turn is admitted. Minting them before
		// a refusal (the editor still reconnecting after a restart) left a
		// session whose owner the browser never received: its cookie from the
		// previous server then failed every retry with "owner mismatch".
		if (!session) {
			studioOwner(req, value.sessionId, true);
			let persisted = null;
			try { persisted = sessionStore.read(value.sessionId); } catch { /* an unreadable history starts the session fresh */ }
			session = { owner: studioOwnerTokens.get(value.sessionId), history: persisted?.history ?? [], persistedItems: persisted?.history?.length ?? 0, meta: persisted?.meta ?? null, turns: new Map(), controller: null, host: null, updatedAt: clock() };
			studioSessions.set(value.sessionId, session);
		}
		session.updatedAt = clock();
		// The turn's line in the session file, before its messages; the user's turn after an edit tells the model what it replaces
		// (session-rewind.mjs), never a turn the user did not write (a task's run, the main agent's own report).
		const epoch = sceneEpoch(value.context.host);
		try { markTurn(sessionStore, value.sessionId, { turnId: value.turnId, revision: value.context.revision?.scene ?? null, epoch, model: value.model ?? null, main: Boolean(value.main) }); } catch (error) { console.warn(`[agent] turn line not written: ${error.message}`); }
		value.editNote = value.hidden || value.task ? undefined : takeEditNote(edits, value.sessionId, value.context.revision?.scene, epoch);
		if (studioRuntime?.handleTurn) { await studioRuntime.handleTurn(value, req, res); return true; }
		const record = { next: 0, events: [], listeners: new Set(), terminal: false }; studioEvents.set(value.turnId, record); session.turns.set(value.turnId, record); session.host = studioIdentity(value.context.host);
		res.setHeader("set-cookie", `studio_owner=${encodeURIComponent(session.owner)}; Path=/agent; HttpOnly; SameSite=Strict`);
		const close = writeStudioStream(res, record, 0);
		// What the supervisor reviews once the turn is over: every frame but text
		// and telemetry, and the last stretch of text the model wrote.
		const turnFrames = [];
		let replySegment = "", lastReply = "";
		const send = event => {
			if (event.type === "text.delta") { replySegment += event.text ?? ""; lastReply = replySegment; }
			else if (!["execution_telemetry", "execution_tool_started", "thinking.delta", "tool.compose", "tool.progress", "sculpt.sketch", "studio.waiting"].includes(event.type)) {
				if (event.type === "tool.start" && !event.review) replySegment = "";
				turnFrames.push(event);
			}
			emitStudioEvent(value.turnId, event); value.observe?.(event);
		};
		// The Studio turn is measured exactly like the Workflow turn, correlated by
		// the turn id the host already owns (the frozen envelope carries no room
		// for a second one).
		const telemetry = createTurnTelemetry(send, value.turnId, { value, env, carry: frame => emitStudioEvent(value.turnId, frame) }); // carry: another run's row is no progress of this turn (value.observe)
		let turnOutcome = "succeeded", turnFailureCode = null, toolFailed = false;
		const controller = new AbortController(); session.controller = controller; session.activeTurnId = value.turnId; session.activeText = value.hidden ? null : value.text;
		// Admission is the document identity plus the exact scene revision each
		// command expects. Per-entity tokens are deliberately absent: the revision
		// already moves whenever any authored content changes, and a turn's second
		// edit to the same entity would otherwise carry a token the first edit retired.
		const admission = {
			commandId: () => randomUUID(), host: studioIdentity(value.context.host), revision: value.context.revision.scene,
			// Read at the admitted host: a scene action may have opened another
			// scene of this workspace during the turn (studio-tools adopts it).
			snapshot: async () => {
				const host = { ...value.context.host, ...admission.host };
				return studioRuntime?.readContext ? await studioRuntime.readContext(host) : await authoritativeStudioContext({ ...value, context: { ...value.context, host } }, hub);
			},
			// Re-admits at the live revision and hands back the context it read, which
			// the tools compare against what the agent last saw (studio-rebase.mjs).
			refresh: async () => {
				const refreshed = await admission.snapshot();
				admission.revision = refreshed.revision.scene;
				return refreshed;
			},
		};
		// What the agent sees of the editor's actions under the lowvis engine (agent-view.mjs); tools.internal stays whole.
		const agentView = (await import("./agent-view.mjs")).turnAgentView({ env, value, current, invoke: (name, args) => tools.internal.invoke(name, args) });
		// sleep: a wait for the user's gesture ends when the editor says it did (studio-events.mjs sleeper)
		const sleep = changes.sleeper({ workspaceId: value.context.host.workspaceId }), { taskHearing, turnHeard } = await import("./event-delivery.mjs");
		const tools = createStudioTools({ liveHub: hub, workspaceHandle: value.context.host.workspaceHandle, session: { signal: controller.signal, admission, actionIndex: current?.actionIndex ?? [], baseline: value.context, sleep, onGestureWait: waiting => send({ type: "studio.waiting", reason: "gesture", waiting }) }, resolveImage: async (id, correlation) => hub.command("resolve_studio_image", { imageId: id, ...correlation }, value.context.host.workspaceHandle) });
		const turnTransaction = studioTransaction({ hub, context: current, turnId: value.turnId, admission, task: value.task, signal: controller.signal, plain: Boolean(value.main), onWait: waiting => send({ type: "studio.waiting", reason: "gesture", waiting }) }); // the user mid-drag (studio-busy-wait.mjs)
		// The lowvis motion engine (bin/agent/lowvis-turn.mjs, prototype) runs its own model key: the lowvis authoring loop, then the clip installed as scene content.
		if (await (await import("./lowvis-turn.mjs")).runLowvisTurn({ value, session, send, close, res, controller, studioTools: tools, hub, studioRunners, env, models: ensureWorkflowModels, studioIdentity, admission })) return true;
		// The v4 motion engine (bin/agent/v4/dispatch.mjs) runs its own model keys: one Claude Code agent with the v4 tools, or the same tools on the pi runner (a motion task's run: inside its task transaction). Every other model goes on below.
		if (await (await import("./v4/dispatch.mjs")).runV4Turn({ value, session, send, close, res, controller, studioTools: tools, hub, sessionStore, models: ensureWorkflowModels, env, clock, studioIdentity, admission, studioRunners, transaction: turnTransaction, fauxProvider, makeRunner: async () => createAgentRunner({ models: await ensureWorkflowModels(), fauxProvider, sessionStore, clock, codexBaseUrl, cliproxyBaseUrl, auth, env }) })) return true;
		// hearing: a task run's events, on the runner below only (a turn the two engines above ran has returned: no receiver is left open)
		const hearing = value.task ? taskHearing({ events: changes, sessionId: value.sessionId, workspaceId: value.context.host.workspaceId, taskId: value.task.taskId }) : null;
		// An edit of an object the last motion uses answers how it now differs from the motion's box (motion-fit.mjs).
		const modelTools = (hearing?.tools ?? (list => list))((await import("./motion-fit.mjs")).turnFitView({ value, env, hub }).tools(agentView.tools(tools.map(tool => ({
			...tool,
			handler: async (args, call) => {
				const result = await tool.handler(args, call);
				if (!result || !Array.isArray(result.visualRefs) || !result.visualRefs.length) return result;
					const ref = result.visualRefs.find(item => item?.imageId || item?.id);
				if (!ref) return result;
				const visual = await tools.resolveImage(ref.imageId || ref.id, { receiptId: result.receiptId, revision: result.revision });
				return { ...result, visualStatus: visual.visualStatus, imageId: visual.imageId, revision: visual.revision, receiptId: visual.receiptId, ...(visual.dataUrl ? { dataUrl: visual.dataUrl } : {}) };
			},
		})))));
		// The motion tool (motion-door.mjs): body motion of rig characters goes to the motion environment.
		const motionDoor = await (await import("./motion-door.mjs")).turnMotionDoor({ value, env, models: ensureWorkflowModels, hub, tools, transaction: turnTransaction, admission, signal: controller.signal, report: telemetry.motionRun, events: changes, tell: (turnId, frame) => { if (studioEvents.has(turnId)) emitStudioEvent(turnId, frame); } }); // tell: never to a turn whose record is gone
		// What the events that concern this turn tell it at its next step (event-delivery.mjs; agent-runner.mjs prepareNextTurn): a task's
		// editor events, the coordinator's board events, a motion of the turn that ended. The panel sees each note's names and size.
		const heard = turnHeard([hearing?.heard, value.main?.heard && (() => value.main.heard({ reviewing })), motionDoor?.heard], send);
		// The turn's step checklist (plan-tool.mjs): the model calls it directly or inside a script, and the panel shows it.
		// A script's tools tell the motion door every id they change (motionDoor.nested), so a running motion's guard sees past the summary.
		// A script that fails keeps the calls that went through, as separate tool calls do: its result names the failed
		// call and the rows that stay (script-tool.mjs failedAt); the turn is still one undo step for the user.
		const plan = createPlanTool({ emit: send }), scriptTool = createScriptTool({ tools: motionDoor ? motionDoor.nested([...modelTools, plan.nested]) : [...modelTools, plan.nested], signal: controller.signal, emit: send });
		let frameObservation;
		if (value.attachFrame) {
			const captured = await hub.command("capture_framing_png", {}, value.context.host.workspaceHandle);
			if (!captured?.dataUrl?.startsWith("data:image/")) throw new StudioProtocolError("TARGET_NOT_READY", "The current frame has no image bytes.");
			const match = /^data:([^;]+);base64,(.*)$/.exec(captured.dataUrl);
			frameObservation = { data: match[2], mimeType: match[1], revision: captured.revision, receiptId: captured.receiptId };
		} else if (!value.main && (await import("./studio-context-budget.mjs")).wantsPlan({ text: value.text, characterCount: value.context.scene?.characterCount ?? 0, shots: value.context.shots?.length ?? 0, planSeen: session.planSceneId === value.context.host.sceneId })) {
			// A staging or coverage request sees the top-view plan, and so does a staged scene's first turn here (once per scene).
			try {
				const captured = await hub.command("capture_plan_png", {}, value.context.host.workspaceHandle);
				const match = /^data:([^;]+);base64,(.*)$/.exec(captured?.dataUrl ?? "");
				if (!match) throw new Error("The plan capture has no image bytes.");
				frameObservation = { kind: "plan", data: match[2], mimeType: match[1], revision: captured.revision ?? value.context.revision?.scene ?? null, receiptId: captured.receiptId }; session.planSceneId = value.context.host.sceneId;
			} catch (error) {
				console.warn(`[agent] plan observation skipped: ${error.message}`);
			}
		}
		const telemetryTools = new Map();
		const emitFrame = frame => {
			if (frame.type === "tool.start") {
			telemetryTools.set(frame.callId, { execution: telemetry.toolStarted(agentToolCategory(frame.name, frame.args), frame.name), name: frame.name });
			return send(frame);
			}
			if (frame.type === "tool.done") {
			const record = telemetryTools.get(frame.callId);
			if (record && frame.ok && frame.result?.ok && frame.result?.authored) telemetry.applied();
			if (!frame.ok) {
				toolFailed = true;
				// The panel shows a refusal's first line; the facts line after it is the model's (refusal.mjs). The sidecar's own
				// unknown-field refusal (tool-arguments.mjs) is shortened as before; the editor's ("$.args has ...") stays whole.
				if (typeof frame.error === "string") frame.error = /^INVALID_ARGUMENT: [^$\s]\S* has unknown fields? /.test(frame.error) ? "INVALID_ARGUMENT: Unexpected field." : frame.error.split("\n")[0];
			}
			// A command the sidecar re-sent once (stale revision, busy gesture) is
			// marked on the frame itself; the receipt carries autoRebased and a warning.
			if (frame.ok && frame.result?.autoRebased === true) frame.autoRebased = true;
			send(frame);
			if (record) {
				record.execution.executed(frame.ok ? "succeeded" : (controller.signal.aborted ? "cancelled" : "failed"));
				record.finished = true;
			}
			return;
			}
			if (frame.type === "error") {
			turnOutcome = controller.signal.aborted || frame.code === "aborted" ? "cancelled" : "failed";
			turnFailureCode = controller.signal.aborted || frame.code === "aborted" ? "aborted" : failureCodeOf(frame);
			return send(frame);
			}
			if (frame.type === "done") {
			const correction = value.main?.check(lastReply); if (correction) send({ type: "text.delta", text: correction });
			// the run record of its events (studio-events.mjs): a task's, by name (unread ones the run ended before reading: its next run reads the scope again), and each wait kind's sleeps, ms slept and the ones an event ended
			if (hearing || Object.keys(sleep.waits).length) send({ type: "event.stats", ...hearing?.close(), waits: sleep.waits }); motionDoor?.closed?.(); // closed: the turn's motion.ended receiver (motion-events.mjs)
			// a turn the model finished stays succeeded after failed tool calls; the page counts them (agent-turn-telemetry.js tool_failed)
			telemetry.finished(turnOutcome, turnFailureCode || "tool_failed", frame);
			// Marked before the done frame leaves, so a client that asks for the
			// review the moment its stream ends finds it pending, not absent.
			// Off by default: only a turn sent with value.supervisor === true is reviewed.
			if (supervisor && process.env.COZYCLAY_SUPERVISOR !== "off" && value.supervisor === true && !controller.signal.aborted && shouldSupervise(turnFrames)) record.supervisor = "pending";
			}
			send(frame);
		};
		// A scripted model has fixed replies: it takes a review only when its test asks.
		// A box project's plain turn (src/scene-form.js) works through the scene script (box-script-tools.mjs): four tools, a short
		// spec for its prompt and the scene as script for its context; its eval answers the measured notes itself, so no review.
		// COZYCLAY_KERNEL=1: the native scene kernel owns the box project's document (box-kernel-session.mjs); the page follows it
		// and sends its own edits as patches, over the live hub's events (`changes`)
		const boxScript = value.context?.scene?.form === "box" && !value.main && !value.task
			? (env ?? process.env).COZYCLAY_KERNEL === "1" ? await import("./box-kernel-session.mjs").then(m => m.kernelBoxTurn({ sessionId: value.sessionId, hub, workspaceId: value.context.host.workspaceId, events: changes, env: env ?? process.env })) : await import("./box-script-tools.mjs").then(m => ({ tools: m.createBoxScriptTools({ invoke: tools.internal.invoke, resolveImage: tools.resolveImage, transaction: turnTransaction, key: value.sessionId, frameCount: value.context?.scene?.frameCount ?? 360 }), spec: m.BOX_SCRIPT_SPEC, context: m.boxScriptContext(value.context, value.sessionId) }))
			: null;
		const reviewing = !boxScript && process.env.COZYCLAY_AGENT_REVIEW !== "off" && (!fauxProvider || fauxProvider.review === true), persistenceMeta = { sceneName: value.context?.scene?.name ?? value.context?.sceneName ?? null, firstText: value.text, ...(value.task ? { parentId: value.task.parentId, taskId: value.task.taskId } : {}) };
		const modelKey = value.model || (fauxProvider ? `${fauxProvider.provider?.id || fauxProvider.provider || "faux"}/scripted` : "gpt-6-astra");
		let runner = studioRunners.get(value.sessionId);
		if (!runner) {
			runner = createAgentRunner({ models: await ensureWorkflowModels(), fauxProvider, sessionStore, clock, codexBaseUrl, cliproxyBaseUrl, auth, env });
			studioRunners.set(value.sessionId, runner);
		}
		try {
			// from here every way out ends in the done frame below (telemetry.finished): the page follows the turn, while its record is kept and has no ending frame yet
			telemetry.follow(() => !record.terminal && studioEvents.get(value.turnId) === record); if (!session.modelSession) session.modelSession = await runner.openSession(value.sessionId, { surface: "studio" });
			for await (const frame of turnTransaction.run(reviewing && !value.task ? reviewedStart({ start: input => session.modelSession.start(input), signal: controller.signal, settled: value.main?.settled, review: createTurnReview({ invoke: tools.internal.invoke, resolveImage: tools.resolveImage, hub, workspaceHandle: value.context.host.workspaceHandle, scope: value.task?.scope }) }) : input => session.modelSession.start(input))({
				surface: "studio", sessionId: value.sessionId, model: modelKey, effort: value.effort,
				text: value.text, attachments: value.attachments, contextText: encodeStudioContext(value.context, { relations: reviewing ? await turnRelations(hub, value.context.host.workspaceHandle) : null }) + (value.main?.contextText() ?? "") + (motionDoor?.note() ? `\n${motionDoor.note()}` : ""), frameObservation,
				...(boxScript ? { studioContextText: boxScript.context } : {}),
				reportCost: true, reportModel: true, context: value.context, note: value.editNote, tools: boxScript ? boxScript.tools : value.main ? value.main.tools({ studio: modelTools, hub, admission }) : motionDoor ? motionDoor.with([...modelTools, plan.track(scriptTool), plan]) : [...modelTools, plan.track(scriptTool), plan], motionTool: Boolean(motionDoor) && !boxScript, unfinished: motionDoor?.unfinished, motionPending: motionDoor?.pending, heard, planDone: boxScript ? undefined : plan.done, systemPrompt: boxScript ? boxScript.spec : value.main?.systemPrompt, signal: controller.signal, emit: send,
				meta: persistenceMeta,
				quotaEvent: headers => codex?.parseQuotaHeaders ? quotaEvent(codex, headers) : { type: "quota", plan: null, primary: { usedPercent: null, windowMinutes: null, resetAt: null }, credits: { has: null } },
			})) emitFrame(frame);
		} catch (error) {
			const info = errorInfo(error);
			turnOutcome = controller.signal.aborted ? "cancelled" : "failed";
			turnFailureCode = controller.signal.aborted ? "aborted" : agentFailureCode(error, controller.signal, toolFailed);
			send({ type: "error", code: controller.signal.aborted ? "aborted" : frameCodeOf(error), message: info.status === undefined ? error.message : info.message, ...(info.status === undefined ? {} : { status: info.status }) });
			emitFrame({ type: "done" });
		}
		if (controller.signal.aborted) { turnOutcome = "cancelled"; turnFailureCode = "aborted"; }
		if (!record.terminal) emitFrame({ type: "done" });
		// session.host: a scene this turn opened, which a task's coordinator reads next (studio-task-routes.mjs)
		close(); if (!res.writableEnded) res.end(); session.controller = null; session.activeTurnId = null; if (admission.host?.workspaceId === value.context.host.workspaceId) session.host = studioIdentity({ ...value.context.host, ...admission.host });
		// The review starts only now, after the stream has ended, and only ever
		// appends one note to the record: it neither delays nor steers the turn.
		if (record.supervisor === "pending") void (async () => {
			const startedAt = Date.now();
			let frame;
			try {
				frame = await runSupervisor({ registry: await ensureWorkflowModels(), modelKey, effort: process.env.COZYCLAY_SUPERVISOR_EFFORT || "high", turnId: value.turnId, request: value.text, frames: turnFrames, reply: lastReply,
					hub, workspaceHandle: value.context.host.workspaceHandle, admission, baseline: value.context, actions: current?.actionIndex ?? [], previousExchange: followUpExchange(value.text, () => sessionStore.read(value.sessionId)?.history) });
			} catch (error) {
				frame = { type: "supervisor", turnId: value.turnId, verdict: "unavailable", model: modelKey, effort: null, elapsedMs: Date.now() - startedAt, summary: "", items: [], issues: [], fixes: [], droppedFixes: [], counts: { blocker: 0, concern: 0, note: 0, fixes: 0 }, reason: "The supervisor could not start." };
			}
			// COZYCLAY_SUPERVISOR_AUTOFIX=blocker (#743) only marks a note whose
			// blockers carry fixes; turns stay the panel's to start, never the sidecar's.
			if (process.env.COZYCLAY_SUPERVISOR_AUTOFIX === "blocker" && frame.fixes?.some(fix => fix.severity === "blocker")) frame = { ...frame, autofix: { eligible: true, severity: "blocker" } };
			record.supervisor = "done";
			emitStudioEvent(value.turnId, frame);
		})();
		return true;
	};
	// Lazy, like every src/ import here: the minimal legacy-sidecar package omits src/.
	let taskRoutesReady, taskRouter = null;
	const taskRoutes = async (...args) => (await (taskRoutesReady ??= import("./studio-task-routes.mjs").then(({ createStudioTaskRoutes }) => taskRouter = createStudioTaskRoutes({ enabled: studioTasks, handleStudioTurn, events: changes, studioSessions, studioOwnerTokens, studioEvents, emitStudioEvent, writeStudioStream, parseCookies, json, readBody: req => readBody(req, TURN_BODY_LIMIT), limits: taskLimits, motionModel: motionModel ?? (async () => (fauxProvider ? null : (await import("./v4/models.mjs")).motionTaskModel(await (await import("./providers.mjs")).listAgentModels({ auth, codex, models: await ensureWorkflowModels(), env }), env))),
		newRecord: () => ({ next: 0, events: [], listeners: new Set(), terminal: false }),
		validateEnvelope: async value => (await import("../../src/studio-agent-protocol.js")).validateStudioTurnEnvelope(value),
		inspect: async (host, args) => ((await runtime).liveHub || liveHub).command("inspect_studio", args, host.workspaceHandle),
		readContext: async host => studioRuntime?.readContext ? studioRuntime.readContext(host) : authoritativeStudioContext({ context: { host } }, (await runtime).liveHub || liveHub) }))))(...args);
	const handle = async (req, res, path = new URL(req.url, "http://127.0.0.1").pathname) => {
		if (!path.startsWith("/agent/")) return false;
		if (port !== undefined && !allowAgentOrigin(req, typeof port === "function" ? port() : port)) {
			json(res, 403, { error: "forbidden origin" }); return true;
		}
		if (path.startsWith("/agent/turn/") && path.endsWith("/events") && req.method === "GET") {
			if (!await hasAnyCredential()) { json(res, 401, { error: { code: "AUTH_REQUIRED", message: "Sign in or configure a provider key." } }); return true; }
			const turnId = decodeURIComponent(path.slice("/agent/turn/".length, -"/events".length));
			const session = [...studioSessions.values()].find(candidate => candidate.turns.has(turnId)); const record = studioEvents.get(turnId);
			if (!record || !session || parseCookies(req).studio_owner !== session.owner) { json(res, 403, { error: { code: "AUTH_REQUIRED", message: "Studio event stream is not owned by this session." } }); return true; }
			const after = Number(new URL(req.url, "http://127.0.0.1").searchParams.get("after") || 0);
			if (!Number.isSafeInteger(after) || after < 0) { json(res, 400, { error: "invalid cursor" }); return true; }
			writeStudioStream(res, record, after); return true;
		}
		// The supervisor note for one Studio turn (#728): 200 with the note once it
		// exists, held up to SUPERVISOR_WAIT_MS while it is pending, 204 when the
		// turn was never reviewed or the wait ran out.
		if (path.startsWith("/agent/turn/") && path.endsWith("/supervisor") && req.method === "GET") {
			if (!await hasAnyCredential()) { json(res, 401, { error: { code: "AUTH_REQUIRED", message: "Sign in or configure a provider key." } }); return true; }
			const turnId = decodeURIComponent(path.slice("/agent/turn/".length, -"/supervisor".length));
			const session = [...studioSessions.values()].find(candidate => candidate.turns.has(turnId)); const record = studioEvents.get(turnId);
			if (!record || !session) { json(res, 404, { error: "turn not found" }); return true; }
			if (parseCookies(req).studio_owner !== session.owner) { json(res, 403, { error: { code: "AUTH_REQUIRED", message: "Studio supervisor note is not owned by this session." } }); return true; }
			const noContent = () => { res.writeHead(204, { "cache-control": "no-store" }); res.end(); };
			const existing = record.events.findLast(event => event.type === "supervisor");
			if (existing) { json(res, 200, existing); return true; }
			if (record.supervisor !== "pending") { noContent(); return true; }
			await new Promise(resolve => {
				let timer;
				const settle = note => {
					clearTimeout(timer); record.listeners.delete(listener); res.off("close", onClose);
					if (note !== undefined && !res.writableEnded && !res.destroyed) { if (note) json(res, 200, note); else noContent(); }
					resolve();
				};
				const listener = event => { if (event.type === "supervisor") settle(event); };
				const onClose = () => settle(undefined);
				record.listeners.add(listener); res.once("close", onClose);
				timer = setTimeout(() => settle(null), SUPERVISOR_WAIT_MS);
			});
			return true;
		}
		if (path.startsWith("/agent/turn/") && path.endsWith("/steer") && req.method === "POST") {
			const turnId = decodeURIComponent(path.slice("/agent/turn/".length, -"/steer".length));
			let value;
			try {
				value = await readBody(req, TURN_BODY_LIMIT);
				if (!value || typeof value.text !== "string" || !value.text.trim() || !validAttachments(value.attachments) || (value.id !== undefined && (typeof value.id !== "string" || value.id.length > 100))) throw new Error("Invalid request.");
			} catch { json(res, 400, { error: "invalid request" }); return true; }
			// Studio turns are keyed in studioSessions, never in the Workflow
			// `sessions` map, so that lookup alone tells them apart. Only the cookie
			// owner of the Studio session may steer its running turn.
			const studio = [...studioSessions.values()].find(candidate => candidate.turns.has(turnId));
			if (studio && parseCookies(req).studio_owner !== studio.owner) { json(res, 403, { error: { code: "AUTH_REQUIRED", message: "Studio turn is not owned by this session." } }); return true; }
			const session = studio ?? [...sessions.values()].find(candidate => candidate.turnId === turnId);
			if (!session) { json(res, 404, { error: "turn not found" }); return true; }
			const active = studio ? studio.activeTurnId === turnId && studio.controller && !studio.controller.signal.aborted : session.running;
			// turnSteer: the running turn's own loop when it is not the session's pi runner (lowvis-turn.mjs, the motion writer)
			const steer = session.turnSteer ?? session.modelSession?.steer, ended = () => json(res, 409, { error: { code: "NO_ACTIVE_TURN", message: "This turn already ended." } });
			if (!active || !steer) { ended(); return true; }
			const images = (Array.isArray(value.attachments) ? value.attachments : []).map(attachment => {
				const match = /^data:([^;]+);base64,(.*)$/.exec(attachment?.dataUrl || "");
				return match ? { type: "image", data: match[2], mimeType: match[1] } : null;
			}).filter(Boolean);
			// queued: in the turn's steering queue; the turn's stream says steer.received (in the context of its next model
			// call) or steer.dropped (the turn ended first) with this id (steer-inbox.mjs). false: the run ended meanwhile.
			if (await steer(value.text, images, value.id ?? null) === false) { ended(); return true; }
			// the same words, as typed, reach a motion writer this conversation runs (motion-door.mjs; studio-events.mjs steer)
			if (studio && !session.turnSteer) changes.publish({ name: "steer", sessionId: [...studioSessions.entries()].find(([, candidate]) => candidate === studio)?.[0], payload: { text: value.text, images, id: value.id ?? null, turnId } });
			json(res, 200, { ok: true, queued: true }); return true;
		}
		// The edit on the last message: that turn leaves the conversation the model is given and the panel restores (session-rewind.mjs).
		if (path.startsWith("/agent/sessions/") && path.endsWith("/rewind") && req.method === "POST") return handleRewind(req, res, decodeURIComponent(path.slice("/agent/sessions/".length, -"/rewind".length)), { studioSessions, studioRunners, sessionStore, edits, parseCookies, json, readBody: request => readBody(request) });
		if (await providerRoutes(req, res, path)) return true; if (path === "/agent/beats" && req.method === "POST") return /* Export → AI video reference: the session's agent writes each shot's timed beats */ (await import("./shot-beats.mjs")).handleBeats(req, res, { readBody: request => readBody(request, IMAGE_BODY_LIMIT), json, sessionStore, transcriptFromHistory, models: ensureWorkflowModels });
		if (path === "/agent/sessions" && req.method === "GET") {
			const surface = new URL(req.url, "http://127.0.0.1").searchParams.get("surface") || undefined;
			try { json(res, 200, { sessions: sessionStore.list({ surface }) }); }
			catch { json(res, 500, { error: "session history unavailable" }); }
			return true;
		}
		if (path.startsWith("/agent/sessions/") && req.method === "GET") {
			// ?restore=1: the panel's one look-up of the id it stored. A session gone with the last server is an answer, not an error.
			const sessionId = decodeURIComponent(path.slice("/agent/sessions/".length)), missing = () => json(res, new URL(req.url, "http://127.0.0.1").searchParams.get("restore") === "1" ? 200 : 404, { sessionId, missing: true, error: "session not found" });
			// A Studio turn still running for its owner (the panel reloaded mid-turn): the panel attaches to it by turnId,
			// so the message and its progress come back and the next message is not refused as busy. main: the session
			// has a task board (task mode), so the panel follows it and hands it the Studio's new handle.
			const live = studioSessions.get(sessionId), mine = live && parseCookies(req).studio_owner === live.owner;
			const running = mine && live.activeTurnId && live.controller && !live.controller.signal.aborted ? { active: { turnId: live.activeTurnId, ...(live.activeText ? { text: live.activeText } : {}) } } : {};
			try { const persisted = sessionStore.read(sessionId);
				if (!persisted?.history.length && !persisted?.turnErrors && !running.active) { missing(); return true; } // a file of turn lines alone (session-rewind.mjs) holds nothing yet
				json(res, 200, { sessionId, transcript: persisted ? withLastTurnId(sessionStore, sessionId, transcriptFromHistory(persisted.history), transcriptFromHistory) : [], meta: persisted?.meta ?? null, ...running, ...(mine && studioEvents.has(`main:${sessionId}`) ? { main: true } : {}) });
			} catch { missing(); } return true;
		}
		if (path === "/agent/models" && req.method === "GET") {
			try {
				// withMotionModels: the motion engines' picker entries for the engine that is on (lowvis-turn.mjs).
				const [{ listAgentModels }, { withMotionModels }] = await Promise.all([import("./providers.mjs"), import("./lowvis-turn.mjs")]); json(res, 200, await withMotionModels(await listAgentModels({ auth, codex, models: await ensureWorkflowModels(), env }), env));
			} catch (error) { json(res, error.status === 401 ? 401 : 502, { error: errorInfo(error) }); }
			return true;
		}
		if (path === "/agent/image" && req.method === "POST") {
			let value;
			try {
				value = await readBody(req, IMAGE_BODY_LIMIT);
				if (typeof value.prompt !== "string" || !value.prompt.trim() || typeof value.imageDataUrl !== "string" || !value.imageDataUrl.startsWith("data:image/") || (value.referenceDataUrl !== undefined && (typeof value.referenceDataUrl !== "string" || !value.referenceDataUrl.startsWith("data:image/"))) || !validReferences(value.references) || (value.composition !== undefined && !["frame", "sheet"].includes(value.composition)) || (value.quality !== undefined && !["auto", "low", "medium", "high"].includes(value.quality)) || (value.size !== undefined && !IMAGE_SIZES.includes(value.size))) throw new Error("Invalid request.");
			} catch { json(res, 400, { error: "invalid request" }); return true; }
			if (!await auth.getAccessToken().catch(() => null)) { json(res, 401, { error: { code: "auth", message: "Sign in with ChatGPT in the Agent panel." } }); return true; }
			try {
				// Composition guidance (renderGuidance, FRAME_COMPOSITION_GUIDANCE): the
				// node's prompt is intent only; camera, cast and set come from the scene.
				// Scene references (#167) are appended after the frame/reference pair,
				// and the prompt says what each attachment is for.
				const references = Array.isArray(value.references) ? value.references : [];
				// composition "frame": the attached frame was framed by hand (Pose mode), so the shot
				// camera's description would contradict it; the frame alone owns camera and pose.
				// composition "sheet" (Sculpt blueprint): a model sheet, not a shot, so no scene or
				// camera guidance is added; the prompt is sent as written.
				const prompt = value.composition === "sheet"
					? value.prompt
					: value.composition === "frame"
						? `${FRAME_COMPOSITION_GUIDANCE}\n${value.prompt}${referenceGuidance(references)}`
						: `${value.prompt}${await renderGuidance(value.prompt)}${referenceGuidance(references)}`;
				const { composition: _composition, ...request } = value;
				const result = await codex.editImage({ ...request, prompt, extraImages: references.map((entry) => entry.dataUrl) });
				json(res, 200, { dataUrl: `data:image/png;base64,${result.pngBase64}`, width: result.width, height: result.height });
			} catch (error) { json(res, error.status === 401 ? 401 : 502, { error: errorInfo(error) }); }
			return true;
		}
		if (path === "/agent/video/providers" && req.method === "GET") {
			json(res, 200, { providers: createVideoAdapters().map((adapter) => ({ id: adapter.id, name: adapter.name, configured: adapter.configured(), ...(adapter.model ? { model: adapter.model, resolution: adapter.resolution } : {}) })) });
			return true;
		}
		if (path === "/agent/video" && req.method === "POST") {
			let value;
			try {
				value = await readBody(req, IMAGE_BODY_LIMIT);
				if (!value || typeof value.provider !== "string" || typeof value.prompt !== "string" || !value.prompt.trim() || typeof value.imageDataUrl !== "string" || !value.imageDataUrl.startsWith("data:image/") || (value.lastFrameDataUrl !== undefined && (typeof value.lastFrameDataUrl !== "string" || !value.lastFrameDataUrl.startsWith("data:image/"))) || !Number.isFinite(Number(value.durationSeconds)) || Number(value.durationSeconds) < 1 || Number(value.durationSeconds) > 15 || typeof value.aspect !== "string" || (value.model !== undefined && typeof value.model !== "string")) throw new Error("Invalid request.");
				if (value.provider === "fal") validateFalVideoRequest({ model: process.env.FAL_MODEL || undefined, durationSeconds: Number(value.durationSeconds), aspect: value.aspect });
			} catch (error) { json(res, error?.code === "fal-invalid-request" ? 422 : 400, { error: error?.message || "invalid request" }); return true; }
			const adapter = createVideoAdapters().find((entry) => entry.id === value.provider);
			if (!adapter || !adapter.configured()) { json(res, 409, { error: "video provider is not configured" }); return true; }
			try {
				const result = await adapter.generate({ ...value, durationSeconds: Number(value.durationSeconds) });
				json(res, 200, { ...(result.mp4Base64 ? { dataUrl: `data:video/mp4;base64,${result.mp4Base64}` } : { url: result.url }), width: result.width, height: result.height, fps: result.fps, seconds: result.seconds, ...(result.metadataMeasured !== undefined ? { metadataMeasured: result.metadataMeasured } : {}), ...(result.preservation ? { preservation: result.preservation } : {}) });
			} catch (error) {
				// A generated H3 take that fails the plate check is unsafe to show as
				// a locked shot. Keep the distinction visible to the client so it can
				// ask for a retry instead of silently accepting a drifting set.
				const status = ["h3-preservation-failed", "fal-invalid-request"].includes(error?.code) ? 422 : 502;
				json(res, status, { error: error?.message || "video provider failed", ...(error?.preservation ? { preservation: error.preservation } : {}) });
			}
			return true;
		}
		// Task mode: the COZYCLAY_STUDIO_TASKS flag, or one Studio session that opted in (the panel's Tasks switch, studio-task-routes.mjs).
		if (path === "/agent/main" || path.startsWith("/agent/main/") || path.startsWith("/agent/task/")) return taskRoutes(req, res, path);
		if (req.method !== "POST" || !["/agent/turn", "/agent/stop"].includes(path)) {
			json(res, 404, { error: "not found" }); return true;
		}
		let value;
		try {
			value = await readBody(req, TURN_BODY_LIMIT);
			if (value?.surface === "studio") {
				// Lazy only for the minimal legacy-sidecar fixture, which omits src/.
				// Actual npm packages include src; there is exactly one validator.
				const protocol = await import("../../src/studio-agent-protocol.js");
				value = path === "/agent/stop" ? protocol.validateStudioStopEnvelope(value) : protocol.validateStudioTurnEnvelope(value);
			} else if (!value || (value.surface !== undefined && value.surface !== "workflow")
				|| value.context !== undefined || value.turnId !== undefined || typeof value.sessionId !== "string" || !value.sessionId
				|| (path === "/agent/turn" && value.tools !== undefined && (value.tools !== "none" || value.attachFrame === true))
				|| (path === "/agent/turn" && (typeof value.text !== "string"
					|| (value.attachFrame !== undefined && typeof value.attachFrame !== "boolean")
					|| !validAttachments(value.attachments)
					|| (value.model !== undefined && typeof value.model !== "string")
					|| (value.effort !== undefined && !REASONING_EFFORTS.includes(value.effort))))) throw new Error("Invalid request.");
		} catch (error) {
			json(res, 400, { error: error?.name === "StudioProtocolError" ? error.toJSON() : "invalid request" }); return true;
		}
		if (value.surface === "studio") {
			try { return await handleStudioTurn(req, res, value, path); }
			catch (error) { if (error instanceof (await import("../../src/studio-agent-protocol.js")).StudioProtocolError) json(res, 409, { error: error.toJSON() }); else throw error; return true; }
		}
		if (path === "/agent/stop") {
			sessions.get(value.sessionId)?.controller?.abort();
			json(res, 200, { ok: true }); return true;
		}

		res.writeHead(200, { "content-type": "text/event-stream; charset=utf-8", "cache-control": "no-cache", connection: "keep-alive" });
		res.flushHeaders();
		const send = (event) => { if (!res.writableEnded && !res.destroyed) res.write(`data: ${JSON.stringify(event)}\n\n`); };
		let session = sessions.get(value.sessionId);
		if (session?.running) {
			send({ type: "error", code: "busy", message: "busy" }); send({ type: "done" }); res.end(); return true;
		}
		session ||= { images: new Map(), history: [] };
		sessions.set(value.sessionId, session);
		const controller = new AbortController();
		const { signal } = controller;
		Object.assign(session, { running: true, controller, signal, emit: send });
		const disconnect = () => controller.abort();
		res.once("close", disconnect);
		const turnId = typeof value.turn_id === "string" && /^[a-f0-9]{32}$/.test(value.turn_id) ? value.turn_id : null;
		session.turnId = turnId;
		const telemetry = createTurnTelemetry(send, turnId, { env }); // no envelope: the Workflow agent has no motion tool and no tasks, so no run to carry for another turn
		const telemetryTools = new Map();
		let turnOutcome = "succeeded";
		let turnFailureCode = null;
		let toolFailed = false;
		let quota;
		const quotaForResponse = (headers, model) => {
			if (quota) return quota;
			quota = model?.provider === "openai-codex" ? quotaEvent(codex, headers) : {
				type: "quota", plan: null,
				primary: { usedPercent: null, windowMinutes: null, resetAt: null },
				credits: { has: null },
			};
			return quota;
		};
		const emitFrame = (frame) => {
			if (frame.type === "tool.start") {
				telemetryTools.set(frame.callId, { execution: telemetry.toolStarted(agentToolCategory(frame.name, frame.args), frame.name), name: frame.name });
				return send(frame);
			}
			if (frame.type === "tool.done") {
				send(frame);
				const record = telemetryTools.get(frame.callId);
				if (record) {
					if (frame.ok && appliedCanvasResult(record.name, frame.result)) telemetry.applied();
					record.execution.executed(frame.ok ? "succeeded" : (signal.aborted ? "cancelled" : "failed"));
					record.finished = true;
				}
				if (!frame.ok) toolFailed = true;
				return;
			}
			if (frame.type === "error") {
				if (frame.code === "truncated") {
					turnOutcome = "unresolved";
					return;
				}
				turnOutcome = signal.aborted || frame.code === "aborted" ? "cancelled" : "failed";
				turnFailureCode = signal.aborted || frame.code === "aborted" ? "aborted" : failureCodeOf(frame);
				return send(frame);
			}
			if (frame.type === "done") {
				for (const record of telemetryTools.values()) if (!record.finished) {
					record.execution.executed(signal.aborted ? "cancelled" : "failed");
					record.finished = true;
				}
				if (turnOutcome === "unresolved") { delete frame.cost; delete frame.turnModel; return send(frame); }
				// as on the Studio route: a turn the model finished stays succeeded after failed tool calls (the page counts them)
				telemetry.finished(turnOutcome, turnFailureCode, frame);
			}
			send(frame);
		};
		const turn = async () => {
			if (!await hasAnyCredential()) throw Object.assign(new Error("Authentication required."), { status: 401 });
			workflowModels = await ensureWorkflowModels();
			const dependencies = await runtime;
			session.codex = { editImage: (args) => codex.editImage(args) };
			const bare = value.tools === "none";
			const workflowTools = bare ? [] : createAgentTools({ ...dependencies, session, emit: send });
			const runnerKey = bare ? `bare:${value.sessionId}` : value.sessionId;
			let workflowRunner = workflowRunners.get(runnerKey);
			if (!workflowRunner) {
				workflowRunner = bare
					? createAgentRunner({ models: workflowModels, tools: [], systemPrompt: HOST_TURN_PROMPT, clock, fauxProvider, sessionStore: withoutToolCalls(sessionStore), codexBaseUrl, cliproxyBaseUrl, auth, env })
					: createAgentRunner({ models: workflowModels, tools: workflowTools, systemPrompt: SYSTEM_PROMPT, clock, fauxProvider, sessionStore, codexBaseUrl, cliproxyBaseUrl, auth, env });
				workflowRunners.set(runnerKey, workflowRunner);
			}
			// A session switches runners only when the kind of turn changes (a bare turn after a normal one, or back).
			if (!session.modelSession || Boolean(session.modelBare) !== bare) { session.modelSession = await workflowRunner.openSession(value.sessionId, { surface: "workflow" }); session.modelBare = bare; }
			const turnInput = { surface: "workflow", sessionId: value.sessionId, text: value.text, model: value.model || "gpt-6-astra", effort: value.effort, attachments: value.attachments, attachFrame: value.attachFrame, signal, emit: send, quotaEvent: quotaForResponse, reportCost: true, reportModel: true };
			for await (const frame of session.modelSession.start(turnInput)) emitFrame(frame);
		};
		try { await turn(); }
		catch (error) {
			turnOutcome = signal.aborted ? "cancelled" : "failed";
			turnFailureCode = signal.aborted ? "aborted" : agentFailureCode(error, signal, toolFailed);
			if (!signal.aborted) send({ type: "error", ...errorInfo(error, quota) });
			if (!res.writableEnded) emitFrame({ type: "done" });
		}
		finally {
			if (!res.writableEnded) res.end();
			session.running = false;
			res.off("close", disconnect);
		}
		return true;
	};

	handle.close = async () => {
		unsubscribe?.(); leaveHub?.();
		for (const session of sessions.values()) session.controller?.abort();
		for (const session of studioSessions.values()) session.controller?.abort();
		for (const runner of workflowRunners.values()) await runner.close?.();
		for (const runner of studioRunners.values()) await runner.close?.();
		workflowRunners.clear(); studioRunners.clear();
		studioSessions.clear(); studioEvents.clear(); studioOwnerTokens.clear();
		sessions.clear();
		const { liveHub: hub } = await runtime;
		if (hub?.server) {
			for (const socket of hub.server.clients) socket.terminate();
			await new Promise((resolve) => hub.server.close(resolve));
		}
	};
	return handle;
}
