// The execution telemetry of an agent turn (moved unchanged from agent-routes.mjs): one emitter per turn, the tool
// category of a model-facing tool, and which canvas results prove an applied change.
import { randomBytes } from "node:crypto";

// Keep this local relay self-contained: minimal sidecar installs omit src/.
const advisory = (read, fallback) => { try { return read(); } catch { return fallback; } };
const telemetryId = () => advisory(() => randomBytes(16).toString("hex"), null);
const telemetryNow = () => advisory(() => { const value = performance.now(); return Number.isFinite(value) ? value : NaN; }, NaN);
const bucketMs = (ms) => !Number.isFinite(ms) || ms < 1000 ? "lt1s" : ms < 3000 ? "1-3s" : ms < 10000 ? "3-10s" : ms < 30000 ? "10-30s" : "gte30s";
// run_action's family is its action's (src/studio-actions.js and src/commands/ declare the ids): the whole id
// first, else the id's prefix. project.*, export.* and ai.* fit no family and stay "other".
const ACTION_FAMILIES = {
	"sculpt.compare": "scene_read", load_scenes: "scene_write", motion: "motion", view: "view", timeline: "view",
	...Object.fromEntries(["scene", "shot", "character", "characters", "cast", "ik", "object", "objects", "asset", "stage"].map(prefix => [prefix, "scene_write"])),
};
const actionCategory = (action) => typeof action !== "string" ? "other"
	: Object.hasOwn(ACTION_FAMILIES, action) ? ACTION_FAMILIES[action] : ACTION_FAMILIES[Object.hasOwn(ACTION_FAMILIES, action.split(".")[0]) ? action.split(".")[0] : ""] ?? "other";
// The main agent's task board (bin/agent/main-agent.mjs): dispatching and steering tasks is planning; undoing one reverts edits.
const TASK_PLANNING = ["dispatch_task", "dispatch_plan", "steer_task", "cancel_task", "accept_task", "reject_task", "task_board"];
export const agentToolCategory = (name, args) => {
	// Studio families (#1364); run_action and quick_edit take the family of what they run.
	if (name === "run_action") return actionCategory(args?.action);
	if (name === "quick_edit") return args?.tool === "run_action" ? actionCategory(args?.args?.action) : typeof args?.tool === "string" && args.tool !== "quick_edit" ? agentToolCategory(args.tool) : "other";
	if (TASK_PLANNING.includes(name)) return "planning";
	if (["arrange_objects", "arrange_characters", "patch_elements", "frame_shot", "undo_edit", "undo_task"].includes(name)) return "scene_write";
	if (["inspect_studio", "verify_result", "describe_scene", "describe_shot"].includes(name)) return "scene_read";
	if (name === "operate_studio") return "view";
	if (["motion", "motion_result", "design_motion"].includes(name)) return "motion";
	if (name === "plan") return "planning";
	if (name === "script") return "scripting";
	if (name === "run_workflow") return "workflow_run";
	if (name === "describe_workflow" || name === "focus_workflow_node") return "workflow_read";
	if (["add_workflow_node", "update_workflow_node", "remove_workflow_node", "connect_workflow_nodes", "disconnect_workflow_nodes", "set_workflow_node_output"].includes(name)) return "workflow_write";
	if (name === "capture_blocking_frame") return "frame_capture";
	if (name === "add_reference_node") return "scene_write";
	return "other";
};
// These existing canvas commands only return a node/edge after publishing a
// new insertion. Read/focus, generic accepted responses, update no-ops and run
// outputs (which can echo old values) are deliberately not application proof.
export const appliedCanvasResult = (name, result) => {
	if (name === "add_workflow_node" || name === "add_reference_node") return typeof result?.node?.id === "string" && result.node.id.length > 0;
	if (name === "connect_workflow_nodes") return typeof result?.edge?.id === "string" && result.edge.id.length > 0;
	return false;
};

// The closed facts every agent turn end carries (src/analytics-values.js AGENT_TURN_END_VALUES holds the same sets).
const tokens = n => (!(n > 0) ? "0" : n < 1000 ? "lt1k" : n < 10_000 ? "1k-10k" : n < 100_000 ? "10k-100k" : n < 1_000_000 ? "100k-1m" : "gte1m");
// the cost in US dollars as US cents
const cents = dollars => { const c = dollars * 100; return !(c > 0) ? "0" : c < 1 ? "lt1" : c < 10 ? "1-10" : c < 100 ? "10-100" : c < 500 ? "100-500" : "gte500"; };
const count = n => { const c = Number.isFinite(n) ? Math.max(0, Math.floor(n)) : 0; return c <= 3 ? String(c) : c <= 5 ? "4-5" : c <= 10 ? "6-10" : "gte11"; };
// The model's family, never its id: the families of the models the providers serve (bin/agent/providers.mjs), else "other".
const FAMILIES = [["claude_opus", /claude.*opus|^opus/], ["claude_sonnet", /claude.*sonnet|^sonnet/], ["claude_haiku", /claude.*haiku|^haiku/], ["claude_fable", /claude.*fable|^fable/],
	["claude_other", /claude/], ["gpt", /gpt|^o\d|codex/], ["gemini", /gemini/], ["minimax", /minimax/], ["kimi", /kimi/], ["scripted", /^scripted$/]];
/** The closed family of a model id ("claude-opus-5-5" -> "claude_opus"), else "other". */
const modelFamily = id => (typeof id !== "string" ? "other" : FAMILIES.find(([, pattern]) => pattern.test(id.toLowerCase().split("/").at(-1)))?.[0] ?? "other");
// The motion engine the launch runs (src/lowvis/studio/figure.js oldMotionEngine: "old" only when it says so).
const engineOf = env => (env?.COZYCLAY_MOTION_ENGINE === "old" ? "old" : "lowvis");

// motion:run_finished of a run no page turn follows when it settles: a task's run (task mode), or a run that outlived
// the turn that started it. It goes out with a turn of its conversation the page follows (one that runs now, else the
// next one), under that turn's id, ran_in saying where it ran. A conversation keeps at most 8 waiting, 64 conversations.
// pageTurns: per conversation, the turns the page follows now ({ deliver, live }, the newest last). A turn enters with
// follow() and leaves with finished(); one that ended any other way (its stream closed, its record retired) answers
// live() false and is let go here, so a row never goes to a turn nobody reads.
const pageTurns = new Map(), waiting = new Map();
const liveTurns = conversation => {
	const turns = (pageTurns.get(conversation) ?? []).filter(turn => advisory(() => turn.live() === true, false));
	if (turns.length) pageTurns.set(conversation, turns); else pageTurns.delete(conversation);
	return turns;
};
function reportDetached(conversation, props) {
	if (conversation == null) return;
	const turn = liveTurns(conversation).at(-1);
	if (turn) { turn.deliver(props); return; }
	const list = waiting.get(conversation) ?? [];
	list.push(props); waiting.delete(conversation); waiting.set(conversation, list.slice(-8));
	while (waiting.size > 64) waiting.delete(waiting.keys().next().value);
}

/**
 * One execution-telemetry emitter, shared by both surfaces. The turn that owns
 * the correlation id owns its frames: a turn without one stays unobserved
 * rather than emitting frames nothing can correlate.
 * value: the turn's envelope (sessionId, task, hidden, main): the page can follow the turn unless it is a task's run or
 * the coordinator's hidden report turn. env: the launch's (its motion engine). carry: where a row of another run goes
 * out on this turn's stream (follow); the route gives one that only writes the frame, so such a row never counts as
 * this turn's own progress (the coordinator's no-progress guard reads what send sends, studio-task-routes.mjs).
 */
export function createTurnTelemetry(send, turnId, { value = null, env = process.env, carry = send } = {}) {
	const turnStartedAt = telemetryNow();
	let applied = false, ended = false, followed = null;
	const emit = (event, props, toolId) => advisory(() => {
		if (turnId) send({ type: "execution_telemetry", event, props, ...(toolId ? { telemetry_id: toolId } : {}) });
	});
	const conversation = value ? value.task?.parentId ?? value.sessionId ?? null : null;
	const page = Boolean(value && !value.task && !value.hidden && turnId && conversation != null);
	const deliver = props => emit("motion:run_finished", { turn_id: turnId, ...props });
	const unfollow = () => advisory(() => {
		if (!followed) return;
		const turns = (pageTurns.get(conversation) ?? []).filter(turn => turn !== followed);
		if (turns.length) pageTurns.set(conversation, turns); else pageTurns.delete(conversation);
		followed = null;
	});
	return {
		/** The page follows this turn from here until finished(): the rows that waited for its conversation go out now,
		 *  and a task's run or a late run of the conversation that settles meanwhile goes out through it. The route calls
		 *  it once the turn is certain to end in finished() (a turn refused or handed to another engine before that never
		 *  takes a row). live(): false once the turn's stream can no longer carry a frame. */
		follow(live = () => true) {
			advisory(() => {
				if (!page || followed || ended || live() !== true) return;
				followed = { deliver: props => advisory(() => carry({ type: "execution_telemetry", event: "motion:run_finished", props: { turn_id: turnId, ...props } })), live };
				pageTurns.set(conversation, [...liveTurns(conversation), followed]);
				for (const props of waiting.get(conversation) ?? []) followed.deliver(props);
				waiting.delete(conversation);
			});
		},
		/** One tool execution: the started frame now, its outcome when it ends. `name`: the tool's own name, which the
		 *  browser sends only when it is on its closed list (src/analytics-values.js AGENT_TOOL_NAMES), else as "other". */
		toolStarted(category, name) {
			const startedAt = telemetryNow();
			const toolId = telemetryId();
			const tool_name = typeof name === "string" ? name.slice(0, 64) : "other";
			advisory(() => { if (turnId && toolId) send({ type: "execution_tool_started", turn_id: turnId, telemetry_id: toolId, tool_category: category, tool_name }); });
			return {
				elapsedMs: () => Math.round(telemetryNow() - startedAt),
				executed: (outcome) => {
					if (toolId) emit("agent:tool_executed", { turn_id: turnId, tool_category: category, tool_name, outcome, duration_bucket: bucketMs(telemetryNow() - startedAt) }, toolId);
				},
			};
		},
		/** One run of the motion tool (motion-telemetry.mjs motionRunProps): closed values only. A run of this turn goes
		 *  under its id (ran_in "turn"); a task's run, or one that settles after the turn's terminal frame (it outlived
		 *  the turn), goes with a page turn of its conversation (reportDetached), never through this turn's record: a
		 *  frame must not bring back the event record of a turn that was retired (agent-routes.mjs emitStudioEvent). */
		motionRun: (props) => {
			if (value?.task) reportDetached(conversation, { ...props, ran_in: "task" });
			else if (ended || (followed && advisory(() => followed.live() !== true, true))) reportDetached(conversation, { ...props, ran_in: "after_turn" });
			else deliver({ ...props, ran_in: "turn" });
		},
		/** The first proof that the scene actually changed, once per turn. */
		applied: () => advisory(() => { if (!applied) { applied = true; emit("agent:result_applied", { turn_id: turnId }); } }),
		/** The terminal frame, with the turn's closed facts (turnFacts) read from done, its done frame (agent-runner.mjs). */
		finished: (outcome, failureCode, done = null) => {
			ended = true;
			unfollow();
			emit(`agent:turn_${outcome}`, {
				turn_id: turnId,
				duration_bucket: bucketMs(telemetryNow() - turnStartedAt),
				...(outcome !== "succeeded" ? { failure_code: failureCode } : {}),
				...advisory(() => turnFacts(done, value, env), {}),
			});
		},
	};
}

/**
 * The closed facts of a turn end: the motion engine; from done (agent-runner.mjs, asked with reportCost and reportModel)
 * the tokens, the cost, the provider and the model's family; and a coordinator's task counts (studio-task-routes.mjs
 * tally: tasks queued and ended since the last turn that took them). The cost and the model leave the done frame here
 * unless the turn reports its cost to the panel (a task's run, the coordinator's turn), as before.
 */
function turnFacts(done, value, env) {
	const usage = done?.usage, model = done?.turnModel, cost = Number.isFinite(done?.cost) ? done.cost : null;
	if (done && typeof done === "object") { delete done.turnModel; if (!(value?.task || value?.main)) delete done.cost; }
	const tasks = typeof value?.main?.tally === "function" ? value.main.tally() : null;
	return {
		engine: engineOf(env),
		...(usage ? { tokens_in: tokens(usage.input), tokens_out: tokens(usage.output), tokens_cache_read: tokens(usage.cacheRead) } : {}),
		...(cost === null ? {} : { cost_cents: cents(cost) }),
		...(typeof model?.provider === "string" ? { provider: model.provider.slice(0, 64) } : {}),
		...(model ? { model_family: modelFamily(model.id) } : {}),
		...(tasks ? { tasks_dispatched: count(tasks.dispatched), tasks_ok: count(tasks.ok), tasks_failed: count(tasks.failed), tasks_stopped: count(tasks.stopped) } : {}),
	};
}
