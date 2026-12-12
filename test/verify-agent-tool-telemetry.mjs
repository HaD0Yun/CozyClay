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
import { motionRunProps, reportedRun } from "../bin/agent/motion-telemetry.mjs";
import { createPlanTool } from "../bin/agent/plan-tool.mjs";
import { createScriptTool } from "../bin/agent/script-tool.mjs";
import { createMainTools } from "../bin/agent/main-agent.mjs";
import { createBoxKernelTools } from "../bin/agent/box-kernel-tools.mjs";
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
		...STUDIO_TOOLS, ...createBoxKernelTools({}).map(tool => tool.name), ...door.with([]).map(tool => tool.name), createPlanTool({ emit: () => {} }).name, createScriptTool({}).name,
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
	// what the writer did (motion-run.mjs answer): compiles, model calls (counts), rows its last compile left, a Missing
	// line that names something, an edit of a kept motion; never the words of the report or of the Missing line
	const edited = { ...clip, compiles: 3, counts: { modelCalls: 7, shots: 4 }, rowsLeft: 2, missing: "a private ladder", kept: { name: "private take", characters: ["c1"] } };
	const writer = { missing_reported: false, edit: false };
	const cases = [
		[{ done: clip, ms: 95_000 }, { outcome: "ok", duration: "1-2m", frames: "30-120", characters: "2", ...writer }],
		[{ done: edited, ms: 95_000 }, { outcome: "ok", duration: "1-2m", frames: "30-120", characters: "2", compiles: "3", model_calls: "6-10", rows_left: "2", missing_reported: true, edit: true }],
		[{ done: { installed: false, frames: 0, characterIds: [], notInstalled: "Install: no", compiles: 0, counts: { modelCalls: 12 } }, ms: 40_000 }, { outcome: "refused", reason: "kept", duration: "30-60s", characters: "0", compiles: "0", model_calls: "gte11", ...writer }],
		[{ done: { installed: false, frames: 500, characterIds: [] }, ms: 400_000, scene: true }, { outcome: "refused", reason: "scene", duration: "gte5m", frames: "gte481", characters: "0", ...writer }],
		[{ error: Object.assign(new Error("The Studio refused: private"), { code: "studio" }), ms: 12_000 }, { outcome: "refused", reason: "studio", duration: "10-30s" }],
		[{ error: Object.assign(new Error("proxy down"), { code: "upstream" }), ms: 2000 }, { outcome: "failed", reason: "upstream", duration: "lt10s" }],
		[{ error: new Error("no code") }, { outcome: "failed", reason: "other", duration: "lt10s" }],
		[{ error: Object.assign(new Error("stopped"), { code: "aborted" }), ms: 200_000 }, { outcome: "cancelled", reason: "aborted", duration: "2-5m" }],
		[{ done: { installed: false, frames: 24, characterIds: [] }, stopped: true, ms: 5000 }, { outcome: "cancelled", reason: "aborted", duration: "lt10s", frames: "lt30", characters: "0", ...writer }],
	];
	const allowed = STRICT_EVENT_KEYS["motion:run_finished"];
	assert.deepEqual([...allowed].sort(), ["characters", "compiles", "duration", "edit", "frames", "missing_reported", "model_calls", "outcome", "ran_in", "reason", "rows_left", "turn_id"]);
	for (const [input, expected] of cases) {
		assert.deepEqual(motionRunProps(input), expected, JSON.stringify(input));
		// through the sidecar's frame and the browser turn: the allowed keys only, under the turn's analytics id
		const { turn, of } = browserTurn();
		sidecarFor(turn).motionRun(motionRunProps(input));
		const [row] = of("motion:run_finished");
		assert.ok(row, `sent: ${expected.outcome}`);
		assert.deepEqual(row.props, { ...expected, ran_in: "turn", turn_id: turn.turnId });
		assert.ok(Object.keys(row.props).every(key => allowed.includes(key)), "only the allowed keys");
		assert.deepEqual(sanitizeProps("motion:run_finished", row.props), row.props, "every key passes the strict schema");
	}
	// a frame with any other key or value is dropped whole
	for (const bad of [{ outcome: "ok", request: "she waves" }, { outcome: "great" }, { outcome: "ok", frames: "96" }, { duration: "lt10s" }]) {
		const { turn, of } = browserTurn();
		turn.frame({ type: "execution_telemetry", event: "motion:run_finished", props: { turn_id: HOST_TURN, ...bad } });
		assert.equal(of("motion:run_finished").length, 0, JSON.stringify(bad));
	}
	// a turn with no envelope (no conversation): a run that settles after its terminal frame sends nothing through it
	const late = [], over = createTurnTelemetry(frame => late.push(frame), HOST_TURN);
	over.motionRun(motionRunProps({ done: clip, ms: 1000 }));
	over.finished("succeeded", null);
	over.motionRun(motionRunProps({ done: clip, ms: 1000 }));
	assert.deepEqual(late.map(frame => frame.event), ["motion:run_finished", "agent:turn_succeeded"], "no motion frame after the turn's terminal frame");
	console.log("PASS motion:run_finished carries only the allowed keys for each outcome");
}

{
	// Before 3.3.7 a task's run and a run that outlived its turn sent nothing. Now each goes with a turn of its
	// conversation the page follows (the one running, else the next), under that turn's id, ran_in saying where it ran.
	const env = {}, frames = [], sink = id => frame => { if (frame.event === "motion:run_finished") frames.push({ id, ...frame }); };
	const props = motionRunProps({ done: { installed: true, frames: 96, characterIds: ["c1"], compiles: 2 }, ms: 1000 });
	const first = createTurnTelemetry(sink("first"), "first", { value: { sessionId: "conv-a", turnId: "first" }, env });
	first.finished("succeeded", null);
	first.motionRun(props); // outlived its turn: no page turn of conv-a runs now, so it waits
	const task = createTurnTelemetry(sink("task"), "task-turn", { value: { sessionId: "task-session", turnId: "task-turn", task: { parentId: "conv-a", taskId: "t1" } }, env });
	task.motionRun(props); // a task's run: never on the task's own stream
	createTurnTelemetry(sink("other"), "other", { value: { sessionId: "conv-b", turnId: "other" }, env }).follow(); // another conversation hears none
	// a turn of conv-a that never reaches its run (refused, or handed to another engine: the route never calls follow) takes
	// no row, and neither does a task's run or the coordinator's hidden turn, whatever it calls
	createTurnTelemetry(sink("refused"), "refused", { value: { sessionId: "conv-a", turnId: "refused" }, env });
	task.follow();
	createTurnTelemetry(sink("hidden"), "hidden", { value: { sessionId: "conv-a", turnId: "hidden", hidden: true }, env }).follow();
	assert.deepEqual(frames, [], "nothing yet: no page turn of conv-a runs");
	const next = createTurnTelemetry(sink("next"), "next", { value: { sessionId: "conv-a", turnId: "next" }, env });
	next.follow(); next.follow();
	assert.deepEqual(frames.map(frame => [frame.id, frame.event, frame.props.turn_id, frame.props.ran_in]), [["next", "motion:run_finished", "next", "after_turn"], ["next", "motion:run_finished", "next", "task"]]);
	frames.length = 0;
	task.motionRun(props); // while a page turn of conv-a runs, at once through it
	assert.deepEqual(frames.map(frame => [frame.id, frame.props.ran_in]), [["next", "task"]]);
	next.finished("succeeded", null);
	// A followed turn that ended without its terminal frame (its record was retired, the route threw) is let go: the row
	// waits for the conversation's next turn. Before this, it went to the dead turn and every later row with it.
	frames.length = 0;
	let alive = true;
	const dead = createTurnTelemetry(sink("dead"), "dead", { value: { sessionId: "conv-a", turnId: "dead" }, env });
	dead.follow(() => alive);
	alive = false;
	task.motionRun(props);
	dead.motionRun(props); // its own run after it died: late, not through its dead stream
	assert.deepEqual(frames, [], "a turn that can no longer carry a frame takes no row");
	createTurnTelemetry(sink("thrower"), "thrower", { value: { sessionId: "conv-a", turnId: "thrower" }, env }).follow(() => { throw new Error("gone"); });
	const later = createTurnTelemetry(sink("later"), "later", { value: { sessionId: "conv-a", turnId: "later" }, env });
	later.follow();
	assert.deepEqual(frames.map(frame => [frame.id, frame.props.ran_in]), [["later", "task"], ["later", "after_turn"]]);
	// two turns of the conversation followed at once: the newest carries the row; when it ends, the other one does
	frames.length = 0;
	const newest = createTurnTelemetry(sink("newest"), "newest", { value: { sessionId: "conv-a", turnId: "newest" }, env });
	newest.follow();
	task.motionRun(props); newest.finished("failed", "upstream"); task.motionRun(props); later.finished("cancelled", "aborted"); task.motionRun(props);
	assert.deepEqual(frames.map(frame => frame.id), ["newest", "later"], "the third row waits: no turn of conv-a is followed");
	// the waiting rows are bounded: 8 a conversation, the newest kept
	frames.length = 0;
	for (let n = 0; n < 40; n += 1) task.motionRun(props);
	createTurnTelemetry(sink("flush"), "flush", { value: { sessionId: "conv-a", turnId: "flush" }, env }).follow();
	assert.equal(frames.length, 8, "at most 8 rows wait for a conversation");
	// A carried row leaves through carry alone: the route's send also feeds the coordinator's no-progress guard, and
	// another run's row is no progress of this turn. The turn's own run and its end still go through send.
	const own = [], carried = [];
	const guarded = createTurnTelemetry(frame => own.push(frame.event), "guarded", { value: { sessionId: "conv-d", turnId: "guarded" }, env, carry: frame => carried.push([frame.type, frame.event, frame.props.turn_id, frame.props.ran_in]) });
	guarded.follow();
	createTurnTelemetry(() => {}, "task-d", { value: { sessionId: "task-d", turnId: "task-d", task: { parentId: "conv-d" } }, env }).motionRun(props);
	guarded.motionRun(props);
	guarded.finished("succeeded", null);
	assert.deepEqual([own, carried], [["motion:run_finished", "agent:turn_succeeded"], [["execution_telemetry", "motion:run_finished", "guarded", "task"]]]);
	// through the browser turn: the frame passes the strict schema and leaves under the page turn's analytics id
	const { turn, of } = browserTurn();
	const page = createTurnTelemetry(frame => turn.frame(JSON.parse(JSON.stringify(frame))), HOST_TURN, { value: { sessionId: "conv-c", turnId: HOST_TURN }, env });
	page.follow();
	createTurnTelemetry(() => {}, "task-c", { value: { sessionId: "task-c", turnId: "task-c", task: { parentId: "conv-c" } }, env }).motionRun(props);
	assert.deepEqual(of("motion:run_finished").map(row => row.props), [{ ...props, ran_in: "task", turn_id: turn.turnId }]);
	page.finished("succeeded", null);
	console.log("PASS motion:run_finished of a task's run and of a run that outlived its turn goes with a page turn of its conversation");
}

{
	// Every turn end carries the turn's closed facts: engine, token and cost buckets, provider, the model's family (never
	// its id), a coordinator's task counts; and a turn the model finished after failed tool calls says how many failed.
	const { turn, of } = browserTurn();
	let taken = { dispatched: 3, ok: 1, failed: 1, stopped: 1 };
	const value = { sessionId: "facts", turnId: HOST_TURN, main: { tally: () => { const t = taken; taken = { dispatched: 0, ok: 0, failed: 0, stopped: 0 }; return t; } } };
	const sidecar = createTurnTelemetry(frame => turn.frame(JSON.parse(JSON.stringify(frame))), HOST_TURN, { value });
	sidecar.toolStarted("scene_write", "arrange_objects").executed("failed");
	turn.tool({ type: "tool.start", callId: "c1" }); turn.tool({ type: "tool.done", callId: "c1", ok: false, error: "TARGET_BUSY: private" });
	turn.tool({ type: "tool.start", callId: "c2" }); turn.tool({ type: "tool.done", callId: "c2", ok: true, result: {} });
	const done = { type: "done", usage: { input: 42_000, output: 900, cacheRead: 2_000_000 }, cost: 0.37, turnModel: { provider: "anthropic", id: "claude-opus-5-5-private-suffix" } };
	sidecar.finished("succeeded", "tool_failed", done);
	const [end] = of("agent:turn_succeeded");
	assert.deepEqual(end.props, {
		turn_id: turn.turnId, duration_bucket: "lt1s", authored: false, refused_bucket: "1-2", tool_failed: "1",
		engine: "lowvis", tokens_in: "10k-100k", tokens_out: "lt1k", tokens_cache_read: "gte1m", cost_cents: "10-100", provider: "anthropic", model_family: "claude_opus",
		tasks_dispatched: "3", tasks_ok: "1", tasks_failed: "1", tasks_stopped: "1",
	});
	assert.deepEqual(sanitizeProps("agent:turn_succeeded", end.props), end.props, "every key passes the allowlist");
	assert.ok(!("turnModel" in done), "the model's id leaves the done frame before it reaches the page");
	assert.equal(done.cost, 0.37, "a coordinator turn keeps its cost for the panel");
	// a turn that is not the coordinator's: its cost leaves the done frame too (the panel never showed it); an unknown provider is other
	const plain = browserTurn(), plainDone = { type: "done", usage: { input: 0, output: 0, cacheRead: 0 }, cost: 0, turnModel: { provider: "private-gateway", id: "private/model" } };
	createTurnTelemetry(frame => plain.turn.frame(JSON.parse(JSON.stringify(frame))), HOST_TURN, { value: { sessionId: "plain", turnId: HOST_TURN }, env: {} }).finished("failed", "upstream", plainDone);
	assert.deepEqual(plain.of("agent:turn_failed")[0].props, { turn_id: plain.turn.turnId, duration_bucket: "lt1s", failure_code: "upstream", engine: "lowvis", tokens_in: "0", tokens_out: "0", tokens_cache_read: "0", cost_cents: "0", provider: "other", model_family: "other" });
	assert.deepEqual(Object.keys(plainDone).sort(), ["type", "usage"]);
	// a terminal frame with a fact off its closed list is dropped whole (the browser then ends the turn itself)
	const bad = browserTurn();
	bad.turn.frame({ type: "execution_telemetry", event: "agent:turn_succeeded", props: { turn_id: HOST_TURN, duration_bucket: "lt1s", model_family: "claude-opus-5-5" } });
	assert.equal(bad.of("agent:turn_succeeded").length, 0);
	console.log("PASS every turn end carries engine, tokens, cost, provider, model family, task counts and its failed tool calls");
}

{
	// reportedRun: the run's own promise, one report when it settles, and the install holder's "scene" refusal read on the way.
	const reports = [], report = props => reports.push(props);
	const elsewhere = Object.assign(new Error("Another scene is open"), { code: "scene" });
	const keptOut = { installed: false, frames: 48, characterIds: [] };
	const answer = await reportedRun({ report, exclusive: async () => { throw elsewhere; } }, async held => {
		await assert.rejects(held(async () => ({})), error => error === elsewhere, "the holder's own error reaches the run");
		return keptOut;
	});
	assert.equal(answer, keptOut, "the run's answer is handed on as it is");
	// installed: the holder answers what the install answers
	const went = { installed: true, frames: 96, characterIds: ["c1"] };
	assert.equal(await reportedRun({ report, exclusive: install => install() }, async held => held(async () => went)), went);
	// a run with no holder gets none (motion-run.mjs then installs by itself), and a thrown refusal stays the run's error
	const refusal = Object.assign(new Error("The Studio refused: private"), { code: "studio" });
	await assert.rejects(reportedRun({ report }, async held => { assert.equal(held, undefined); throw refusal; }), error => error === refusal);
	// a report that throws never touches the run
	assert.equal(await reportedRun({ report: () => { throw new Error("telemetry down"); } }, async () => went), went);
	await tick();
	assert.deepEqual(reports, [
		{ outcome: "refused", reason: "scene", duration: "lt10s", frames: "30-120", characters: "0", missing_reported: false, edit: false },
		{ outcome: "ok", duration: "lt10s", frames: "30-120", characters: "1", missing_reported: false, edit: false },
		{ outcome: "refused", reason: "studio", duration: "lt10s" },
	]);
	console.log("PASS reportedRun reports ok, a scene kept out and a Studio refusal once each, and never changes the run");
}

{
	// The tool boundary: turnMotionDoor reports each run of the writer once, when it settles (upstream, cancelled, kept).
	const proxy = createServer((req, res) => { res.writeHead(200, { "content-type": "application/json" }); res.end(JSON.stringify({ data: [{ id: "claude-opus-5-5" }] })); });
	await new Promise(resolve => proxy.listen(0, "127.0.0.1", resolve));
	const env = { CLIPROXY_BASE_URL: `http://127.0.0.1:${proxy.address().port}`, CLIPROXY_API_KEY: "test" };
	const scene = { scene: { characters: [{ id: "c1", at: [0, 0], heading: 0 }], props: [], others: [] }, ids: { characters: { c1: "c1" }, props: {}, switch: [] } };
	const runs = {
		upstream: async () => ({ wallMs: 0, compiles: 0, finished: false, endedBy: "infra", infraError: { message: "proxy down", at: "model call 2" }, report: null, missing: null, final: null }),
		cancelled: ({ signal }) => new Promise(resolve => {
			const stop = () => resolve({ wallMs: 0, compiles: 0, finished: false, endedBy: "stop", report: null, missing: null, final: null });
			if (signal.aborted) stop();
			else signal.addEventListener("abort", stop, { once: true });
		}),
		kept: async () => ({ wallMs: 0, compiles: 2, counts: { modelCalls: 5 }, calls: { shots: [{ status: "ok", rows: { told: 4, quiet: 1, unlisted: 0 } }, { status: "ok", rows: { told: 1, quiet: 3, unlisted: 2 } }, { status: "rejected" }] }, finished: true, report: "No motion fits.\nMissing: a ladder", missing: "a ladder", final: null }),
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
			// the writer's facts as runMotion answered them: the rows the last compile that went through told and left past the bound
			if (name === "kept") assert.deepEqual([reports[0].compiles, reports[0].model_calls, reports[0].rows_left, reports[0].missing_reported, reports[0].edit], ["2", "4-5", "3", true, false]);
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
