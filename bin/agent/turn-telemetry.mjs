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

/**
 * One execution-telemetry emitter, shared by both surfaces. The turn that owns
 * the correlation id owns its frames: a turn without one stays unobserved
 * rather than emitting frames nothing can correlate.
 */
export function createTurnTelemetry(send, turnId) {
	const turnStartedAt = telemetryNow();
	let applied = false, ended = false;
	const emit = (event, props, toolId) => advisory(() => {
		if (turnId) send({ type: "execution_telemetry", event, props, ...(toolId ? { telemetry_id: toolId } : {}) });
	});
	return {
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
		/** One run of the motion tool (motion-telemetry.mjs motionRunProps): closed values only. A run that settles after
		 *  the turn's terminal frame (it outlived the turn) sends none: no browser turn reads it, and a frame must not
		 *  bring back the event record of a turn that was retired (agent-routes.mjs emitStudioEvent). */
		motionRun: (props) => { if (!ended) emit("motion:run_finished", { turn_id: turnId, ...props }); },
		/** The first proof that the scene actually changed, once per turn. */
		applied: () => advisory(() => { if (!applied) { applied = true; emit("agent:result_applied", { turn_id: turnId }); } }),
		finished: (outcome, failureCode) => { ended = true; emit(`agent:turn_${outcome}`, {
			turn_id: turnId,
			duration_bucket: bucketMs(telemetryNow() - turnStartedAt),
			...(outcome !== "succeeded" ? { failure_code: failureCode } : {}),
		}); },
	};
}
