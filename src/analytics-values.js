// Closed property values for the export lifecycle, the session-end beacon, agent tool names and the launch host.
// Kept out of analytics.js so these vocabularies can grow without growing the
// core sanitizer; nothing here imports, so analytics.js can depend on it.

// agent:tool_executed tool_name: the tools the agent's model is given (Studio tools, the motion door, plan, script, the
// task coordinator's, the Workflow canvas's and its frame capture) plus "other"; test/verify-agent-tool-telemetry.mjs holds it to the registry.
export const AGENT_TOOL_NAMES = Object.freeze([
	"inspect_studio", "operate_studio", "arrange_objects", "arrange_characters", "patch_elements", "frame_shot", "verify_result",
	"undo_edit", "run_action", "motion", "motion_result", "plan", "script", "design_motion", "dispatch_task", "dispatch_plan",
	"steer_task", "cancel_task", "accept_task", "reject_task", "task_board", "undo_task", "quick_edit", "add_reference_node",
	"describe_workflow", "add_workflow_node", "update_workflow_node", "remove_workflow_node", "connect_workflow_nodes",
	"disconnect_workflow_nodes", "run_workflow", "set_workflow_node_output", "focus_workflow_node", "describe_scene", "describe_shot",
	"capture_blocking_frame", "eval", "inspect", "tx", "render", "other",
]);
// The closed facts on every agent:turn_<outcome> (bin/agent/turn-telemetry.mjs turnFacts, which makes the same sets): the
// motion engine, token and cost buckets, the model's family (never its id), a coordinator's task counts, and on
// agent:turn_succeeded the failed tool calls the page counted (agent-turn-telemetry.js). provider: turnOriginAllowed.
const AGENT_MODEL_FAMILIES = Object.freeze(["claude_opus", "claude_sonnet", "claude_haiku", "claude_fable", "claude_other", "gpt", "gemini", "minimax", "kimi", "scripted", "other"]);
const TOKEN_BUCKETS = ["0", "lt1k", "1k-10k", "10k-100k", "100k-1m", "gte1m"];
const TURN_COUNT_BUCKETS = ["0", "1", "2", "3", "4-5", "6-10", "gte11"];
export const AGENT_TURN_END_VALUES = Object.freeze({
	engine: ["lowvis", "old"], tokens_in: TOKEN_BUCKETS, tokens_out: TOKEN_BUCKETS, tokens_cache_read: TOKEN_BUCKETS,
	cost_cents: ["0", "lt1", "1-10", "10-100", "100-500", "gte500"], model_family: AGENT_MODEL_FAMILIES,
	tasks_dispatched: TURN_COUNT_BUCKETS, tasks_ok: TURN_COUNT_BUCKETS, tasks_failed: TURN_COUNT_BUCKETS, tasks_stopped: TURN_COUNT_BUCKETS, tool_failed: TURN_COUNT_BUCKETS,
});
export const AGENT_TURN_END_KEYS = Object.freeze(Object.keys(AGENT_TURN_END_VALUES).filter(key => key !== "tool_failed"));
/** One closed turn-end fact (AGENT_TURN_END_VALUES). */
export const turnEndPropAllowed = (key, value) => Object.hasOwn(AGENT_TURN_END_VALUES, key) && AGENT_TURN_END_VALUES[key].includes(value);
// launch_host, registered on npm events: what started this launch (bin/telemetry-state.mjs launchHostOf).
export const LAUNCH_HOST_VALUES = Object.freeze(["installer", "desktop", "store", "none"]);
export const EXPORT_FAILURE_CODES = new Set(["unsupported_codec", "encode_failed", "render_failed", "aborted", "unknown"]);
const COUNT_BUCKETS = new Set(["0", "1-3", "4-10", "gte11"]);
const EXPORT_PROPERTY_VALUES = Object.freeze({
	// No exporter sends workflow_send or the cclayproject format any more; older rows can still hold them.
	export_kind: new Set(["video", "depth_video", "frame", "keyframe_pack", "storyboard", "render_pass", "otio", "ai_reference"]),
	format: new Set(["mp4", "png", "zip", "otio"]),
	surface: new Set(["studio", "workflow", "embed"]),
	duration_bucket: new Set(["lt1s", "1-3s", "3-10s", "10-30s", "gte30s"]),
	failure_code: EXPORT_FAILURE_CODES,
	objects: COUNT_BUCKETS,
	// Where a failed or cancelled export stood: the step and its frame share.
	stage: new Set(["preparing", "encoding", "finalizing", "handoff"]),
	progress: new Set(["0", "1-25", "26-50", "51-75", "76-99"]),
	// export:saved: where the file went, and why it fell back to a download.
	method: new Set(["workspace", "download"]),
	reason: new Set(["none", "unsupported", "no_workspace", "permission", "write_failed"]),
});
const ATTEMPT_ID_PATTERN = /^[a-f0-9]{32}$/;

/** One export:attempt_* or export:saved property, checked against its closed set. */
export function exportPropAllowed(key, value) {
	if (key === "attempt_id" || key === "retry_of") return typeof value === "string" && ATTEMPT_ID_PATTERN.test(value);
	if (key === "is_retry") return typeof value === "boolean";
	return EXPORT_PROPERTY_VALUES[key]?.has(value) ?? false;
}

// scene_source: on scene:created how the scene was made, on scene:loaded where the open came from.
// Rows from older builds can also hold other values (`tutorial`).
const SCENE_SOURCE_VALUES = Object.freeze({
	"scene:created": new Set(["startup", "new_project", "ui"]),
	"scene:loaded": new Set(["local", "starter", "launch"]),
});

/** A scene_source value, checked against the closed set of its event. */
export function sceneSourceAllowed(event, value) {
	return SCENE_SOURCE_VALUES[event]?.has(value) ?? false;
}

// The thrown-value type labels app:error and app:render_crash share (analytics.js
// errorType): built-in Error and DOMException names, else "non_error" or "other".
export const ERROR_TYPE_VALUES = new Set([
	"Error", "TypeError", "RangeError", "ReferenceError", "SyntaxError", "EvalError", "URIError",
	"AggregateError", "AbortError", "TimeoutError", "NotAllowedError", "NotSupportedError", "NotFoundError",
	"NotReadableError", "InvalidStateError", "QuotaExceededError", "SecurityError", "NetworkError",
	"DataCloneError", "OperationError", "EncodingError", "UnknownError", "DOMException", "non_error", "other",
]);
// The studio UI language (locale.js) app:error and app:render_crash carry, so a
// crash can be told apart by in-app language rather than browser language (#1046).
// Read here, not imported from locale.js, to keep the analytics modules light.
export const UI_LOCALE_VALUES = new Set(["en", "ko", "zh", "other"]);
const UI_LOCALE_KEY = "cozyclay.locale";

/** The UI locale label: the stored choice, "en" when none (locale.js's default), "other" for an unknown value. */
export function uiLocale() {
	let value;
	try {
		value = globalThis.localStorage?.getItem(UI_LOCALE_KEY) ?? "en";
	} catch {
		return "en";
	}
	return value === "en" || value === "ko" || value === "zh" ? value : "other";
}
export const SESSION_DURATION_BUCKETS = new Set(["lt1m", "1-5m", "5-15m", "15-30m", "gte30m"]);
// The SDK's session id is a random UUID; nothing else may ride in that slot.
const SESSION_ID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SCENES_TOUCHED_MAX = 20;

/** One app:session_ended property: code-made buckets, a capped count, the SDK session id. */
export function sessionEndedPropAllowed(key, value) {
	if (key === "duration_bucket") return SESSION_DURATION_BUCKETS.has(value);
	if (key === "scenes_touched") return Number.isInteger(value) && value >= 0 && value <= SCENES_TOUCHED_MAX;
	if (key === "session_id") return typeof value === "string" && SESSION_ID_PATTERN.test(value);
	return key.endsWith("_bucket") && COUNT_BUCKETS.has(value);
}

// Session replay for the hosted studio (cozyclay.org/app/) only (#1321). Inputs
// and the agent transcript are masked; the 3D viewport is sampled at a low frame
// rate; console logs and network headers/bodies are never recorded.
export const REPLAY_OPTIONS = Object.freeze({
	maskAllInputs: true,
	maskTextSelector: ".agent-transcript",
	recordHeaders: false,
	recordBody: false,
	captureCanvas: { recordCanvas: true, canvasFps: 2, canvasQuality: "0.4" },
	canvasCapture: { resolutionScale: 0.5 },
});
export const REPLAY_INIT = Object.freeze({ disable_session_recording: false, session_recording: REPLAY_OPTIONS, enable_recording_console_log: false });
export const NO_REPLAY = Object.freeze({ disable_session_recording: true });

/** Replay records the hosted studio only: never the npm package and never the landing page (lite). */
export function recordsReplay(resolved, lite) {
	return resolved?.kind === "enabled" && resolved.distribution === "hosted" && !lite;
}
