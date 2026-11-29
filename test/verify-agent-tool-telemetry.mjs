// #1414: agent:tool_executed names its tool from a closed list held equal to the agent's tool registry, and the motion
// tool reports each run as motion:run_finished with closed values only, sent at the tool boundary.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readdirSync, readFileSync } from "node:fs";
import { sanitizeProps } from "../src/analytics.js";
import { AGENT_TOOL_NAMES } from "../src/analytics-values.js";
import { STRICT_EVENT_KEYS } from "../src/analytics-strict.js";
import { startAgentTurn } from "../src/workflow/agent-turn-telemetry.js";
import { STUDIO_TOOLS } from "../src/studio-agent-protocol.js";
import { createTurnTelemetry } from "../bin/agent/turn-telemetry.mjs";
import { createMotionDoor, turnMotionDoor } from "../bin/agent/motion-door.mjs";
import { motionRunProps } from "../bin/agent/motion-telemetry.mjs";
import { createPlanTool } from "../bin/agent/plan-tool.mjs";
import { createScriptTool } from "../bin/agent/script-tool.mjs";
import { createMainTools } from "../bin/agent/main-agent.mjs";
import { createAgentTools } from "../bin/agent/agent-tools.mjs";

const tick = () => new Promise(resolve => setTimeout(resolve, 0));
const HOST_TURN = "host-turn-1";

// One browser turn fed with the sidecar's own frames: what reaches capture.
function browserTurn() {
	const captured = [];
	const turn = startAgentTurn({ surface: "studio", capture: (event, props) => { captured.push({ event, props }); }, now: () => 0, correlationId: HOST_TURN });
	return { turn, captured, of: name => captured.filter(row => row.event === name) };
}
// The sidecar's emitter for that turn, its frames handed straight to the browser turn.
const sidecarFor = turn => createTurnTelemetry(frame => turn.frame(JSON.parse(JSON.stringify(frame))), HOST_TURN);

{
	// The list is the registry: every tool the agent's model can be given, on every surface, plus "other".
	const door = createMotionDoor({ background: true, run: async () => ({}), mark: async () => null, rollback: async () => null });
	const workflow = createAgentTools({ liveHub: null, handlers: [], session: {} });
	const main = createMainTools({ board: {}, studio: [{ name: "inspect_studio", handler: async () => ({}) }], hub: {}, admission: {}, workspaceHandle: "ws", motion: true, designs: new Map() });
	const registry = [
		...STUDIO_TOOLS, ...door.with([]).map(tool => tool.name), createPlanTool({ emit: () => {} }).name, createScriptTool({}).name,
		...main.map(tool => tool.name), ...workflow.map(tool => tool.name), workflow.internal.capture.name,
	];
	assert.deepEqual([...AGENT_TOOL_NAMES].sort(), [...new Set([...registry, "other"])].sort(), "AGENT_TOOL_NAMES is the agent's tool registry plus other");
	// a model-facing tool of another file under bin/agent/ is a tool this list forgot
	const named = new Set();
	for (const file of readdirSync(new URL("../bin/agent/", import.meta.url)).filter(name => name.endsWith(".mjs"))) {
		const text = readFileSync(new URL(`../bin/agent/${file}`, import.meta.url), "utf8");
		for (const [, name] of text.matchAll(/\bname: "([a-z][a-z_]+)",\s*(?:label|description):/g)) named.add(name);
	}
	assert.ok(named.has("motion") && named.has("script"), "the scan finds the model-facing tools");
	for (const name of named) assert.ok(AGENT_TOOL_NAMES.includes(name), `${name} (a model-facing tool under bin/agent/) is on AGENT_TOOL_NAMES`);
	console.log("PASS AGENT_TOOL_NAMES equals the agent's tool registry");
}

{
	// A name off the list is sent as "other", on the executed frame and on a tool a Stop cancels.
	const { turn, of } = browserTurn(), sidecar = sidecarFor(turn);
	sidecar.toolStarted("motion", "motion").executed("succeeded");
	sidecar.toolStarted("other", "private_unlisted_tool").executed("failed");
	sidecar.toolStarted("scene_write", "arrange_objects");
	turn.cancel();
	assert.deepEqual(of("agent:tool_executed").map(row => [row.props.tool_name, row.props.outcome]), [["motion", "succeeded"], ["other", "failed"], ["arrange_objects", "cancelled"]]);
	for (const row of of("agent:tool_executed")) assert.deepEqual(sanitizeProps("agent:tool_executed", row.props), row.props, "every sent key passes the allowlist");
	// a frame of a sidecar that names no tool still counts, as other
	const bare = browserTurn();
	bare.turn.frame({ type: "execution_telemetry", telemetry_id: "a".repeat(32), event: "agent:tool_executed", props: { turn_id: HOST_TURN, tool_category: "view", outcome: "succeeded", duration_bucket: "lt1s" } });
	assert.equal(bare.of("agent:tool_executed")[0]?.props.tool_name, "other");
	assert.deepEqual(sanitizeProps("agent:tool_executed", { tool_name: "secret_tool", tool_category: "other" }), { tool_category: "other" }, "the allowlist drops a name off the list");
	assert.deepEqual(sanitizeProps("mcp:tool_executed", { tool_name: "plan" }), {}, "MCP keeps its own list");
	console.log("PASS a tool name outside the list is sent as other");
}

{
	// Each outcome as motionRunProps reads it; nothing else rides along.
	const clip = { installed: true, frames: 96, characterIds: ["c1", "c2"], report: "private words", missing: "none" };
	const cases = [
		[{ done: clip, ms: 95_000 }, { outcome: "ok", duration: "1-2m", frames: "30-120", characters: "2" }],
		[{ done: { installed: false, frames: 0, characterIds: [], notInstalled: "Install: no" }, ms: 40_000 }, { outcome: "refused", reason: "kept", duration: "30-60s", characters: "0" }],
		[{ done: { installed: false, frames: 500, characterIds: [] }, ms: 400_000, scene: true }, { outcome: "refused", reason: "scene", duration: "gte5m", frames: "gte481", characters: "0" }],
		[{ error: Object.assign(new Error("The Studio refused: private"), { code: "studio" }), ms: 12_000 }, { outcome: "refused", reason: "studio", duration: "10-30s" }],
		[{ error: Object.assign(new Error("proxy down"), { code: "upstream" }), ms: 2000 }, { outcome: "failed", reason: "upstream", duration: "lt10s" }],
		[{ error: new Error("no code") }, { outcome: "failed", reason: "other", duration: "lt10s" }],
		[{ error: Object.assign(new Error("stopped"), { code: "aborted" }), ms: 200_000 }, { outcome: "cancelled", reason: "aborted", duration: "2-5m" }],
		[{ done: { installed: false, frames: 24, characterIds: [] }, stopped: true, ms: 5000 }, { outcome: "cancelled", reason: "aborted", duration: "lt10s", frames: "lt30", characters: "0" }],
	];
	const allowed = STRICT_EVENT_KEYS["motion:run_finished"];
	assert.deepEqual([...allowed].sort(), ["characters", "duration", "frames", "outcome", "reason", "turn_id"]);
	for (const [input, expected] of cases) {
		assert.deepEqual(motionRunProps(input), expected, JSON.stringify(input));
		// through the sidecar's frame and the browser turn: the allowed keys only, under the turn's analytics id
		const { turn, of } = browserTurn();
		sidecarFor(turn).motionRun(motionRunProps(input));
		const [row] = of("motion:run_finished");
		assert.ok(row, `sent: ${expected.outcome}`);
		assert.deepEqual(row.props, { ...expected, turn_id: turn.turnId });
		assert.ok(Object.keys(row.props).every(key => allowed.includes(key)), "only the allowed keys");
		assert.deepEqual(sanitizeProps("motion:run_finished", row.props), row.props, "every key passes the strict schema");
	}
	// a frame with any other key or value is dropped whole
	for (const bad of [{ outcome: "ok", request: "she waves" }, { outcome: "great" }, { outcome: "ok", frames: "96" }, { duration: "lt10s" }]) {
		const { turn, of } = browserTurn();
		turn.frame({ type: "execution_telemetry", event: "motion:run_finished", props: { turn_id: HOST_TURN, ...bad } });
		assert.equal(of("motion:run_finished").length, 0, JSON.stringify(bad));
	}
	console.log("PASS motion:run_finished carries only the allowed keys for each outcome");
}

{
	// The tool boundary: turnMotionDoor reports each run of the writer once, when it settles (upstream, cancelled, kept).
	const proxy = createServer((req, res) => { res.writeHead(200, { "content-type": "application/json" }); res.end(JSON.stringify({ data: [{ id: "claude-opus-5-5" }] })); });
	await new Promise(resolve => proxy.listen(0, "127.0.0.1", resolve));
	const env = { CLIPROXY_BASE_URL: `http://127.0.0.1:${proxy.address().port}`, CLIPROXY_API_KEY: "test" };
	const scene = { scene: { characters: [{ id: "c1", at: [0, 0], heading: 0 }], props: [], others: [] }, ids: { characters: { c1: "c1" }, props: {}, switch: [] } };
	const runs = {
		upstream: async () => ({ wallMs: 0, compiles: 0, finished: false, endedBy: "infra", infraError: { message: "proxy down", at: "model call 2" }, report: null, missing: null, final: null }),
		cancelled: ({ signal }) => new Promise(resolve => signal.addEventListener("abort", () => resolve({ wallMs: 0, compiles: 0, finished: false, endedBy: "stop", report: null, missing: null, final: null }), { once: true })),
		kept: async () => ({ wallMs: 0, compiles: 0, finished: true, report: "No motion fits.\nMissing: a ladder", missing: "a ladder", final: null }),
	};
	try {
		for (const [name, runScene] of Object.entries(runs)) {
			const reports = [];
			const door = await turnMotionDoor({ value: { sessionId: `tool-telemetry-${name}`, turnId: name, text: "private words", context: { host: { workspaceHandle: "ws" } } }, env, hub: { command: async () => ({}) },
				tools: { internal: { invoke: async () => ({}) } }, transaction: { mark: async () => null, rollback: async () => null }, signal: new AbortController().signal,
				deps: { studioScene: () => scene, readClip: () => null, installClip: async () => ({ ok: true }), runScene }, report: props => reports.push(props) });
			assert.ok(door, "the motion tool exists");
			await door.handler({ request: "she waves" }, {});
			const result = door.with([]).find(tool => tool.name === "motion_result");
			await result.handler(name === "cancelled" ? { stop: true } : {}, {}).catch(() => {});
			await tick();
			const expected = { upstream: { outcome: "failed", reason: "upstream" }, cancelled: { outcome: "cancelled", reason: "aborted" }, kept: { outcome: "refused", reason: "kept" } }[name];
			assert.equal(reports.length, 1, `${name}: one report per run`);
			assert.deepEqual({ outcome: reports[0].outcome, reason: reports[0].reason }, expected, `${name}: ${JSON.stringify(reports)}`);
			assert.ok(!JSON.stringify(reports).includes("private") && !JSON.stringify(reports).includes("waves"), "nothing of the words or the request");
		}
	} finally { proxy.close(); }
	console.log("PASS the motion tool reports each run once at its boundary");
}

{
	// The engine stays free of analytics: no call to the analytics module or to an event under src/lowvis/.
	const files = readdirSync(new URL("../src/lowvis/", import.meta.url), { recursive: true }).filter(name => /\.m?jsx?$/.test(name));
	for (const file of files) {
		const text = readFileSync(new URL(`../src/lowvis/${file}`, import.meta.url), "utf8");
		assert.ok(!/analytics|motion:run_finished|turn-telemetry/.test(text), `src/lowvis/${file} has no analytics`);
	}
	console.log("PASS src/lowvis/ has no analytics calls");
}
