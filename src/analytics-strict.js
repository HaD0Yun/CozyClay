// Events whose every property is checked against its own closed set, never the
// generic "short string" rule. analytics.js asks strictPropValidator(event) once
// per event; a property its validator refuses is dropped.
import { ERROR_TYPE_VALUES, UI_LOCALE_VALUES, sessionEndedPropAllowed } from "./analytics-values.js";
import { FRICTION_SUMMARY_KEYS, frictionPropAllowed } from "./analytics-friction.js";
import { CHECKPOINT_CAP } from "./analytics-session.js";

const LONG_BUCKETS = /*#__PURE__*/ new Set(["lt10s", "10-30s", "30-60s", "1-2m", "2-5m", "gte5m"]);
/** landing:cta_clicked targets: the landing page's links out and copy buttons. */
export const LANDING_CTA_TARGETS = /*#__PURE__*/ Object.freeze(["desktop_access", "desktop_film", "studio", "app", "github", "discord", "npm", "copy_npx", "copy_clone", "copy_mcp", "copy_terminal", "agent_install_doc", "install_open", "node_download", "installer_download", "copy_installer"]);

/** lt10s, 10-30s, 30-60s, 1-2m, 2-5m, gte5m: playback runs outlast bucketMs. */
export function bucketLong(ms) {
	if (!Number.isFinite(ms) || ms < 10_000) return "lt10s";
	if (ms < 30_000) return "10-30s";
	if (ms < 60_000) return "30-60s";
	if (ms < 120_000) return "1-2m";
	if (ms < 300_000) return "2-5m";
	return "gte5m";
}

const oneOf = (...values) => (value) => values.includes(value);
const inSet = (set) => (value) => set.has(value);
const bool = (value) => typeof value === "boolean";
const long = /*#__PURE__*/ inSet(LONG_BUCKETS);

// One closed check per property. The keys are the allowlist (EVENT_PROPERTIES).
const SCHEMAS = /*#__PURE__*/ (() => Object.freeze({
	// error_type: the app:error label set (analytics.js describeError); never a message or stack.
	// locale: the studio UI language (analytics-values.js uiLocale), not the browser's.
	"app:render_crash": { error_type: inSet(ERROR_TYPE_VALUES), locale: inSet(UI_LOCALE_VALUES) },
	"app:gl_lost": { kind: oneOf("unavailable", "context_lost") },
	// How a lost context ended (gl-context-recovery.jsx) and how long it took, bucketed (crash-telemetry.js glWaitBucket).
	"app:gl_recovery": { outcome: oneOf("restored", "reloaded", "left"), wait: oneOf("lt1s", "1-4s", "4-15s", "gte15s") },
	"studio:ready": { boot: oneOf("lt2s", "2-5s", "5-15s", "gte15s") },
	// late_ticks (the late_tick_ratio set) is an estimate: timer ticks that caught up more than one frame,
	// not measured render drops. measured_fps is device:profile's frame_rate_bucket set (bucketFrameRate).
	"playback:summary": {
		duration: long, late_ticks: oneOf("0", "lt5", "5-20", "20-50", "gte50"), max_catchup: oneOf("1", "2", "3-5", "gte6"),
		fps: oneOf("12", "24", "30", "60", "other"), speed: oneOf("0.5", "1", "2", "other"),
		measured_fps: oneOf("lt20", "20-40", "40-55", "gte55", "unknown"),
	},
	// The Export flyout opening (export-menu-telemetry.js); shots is analytics.js bucketCount.
	"export:menu_opened": {
		surface: oneOf("studio", "embed"), webcodecs: bool, shots: oneOf("0", "1-3", "4-10", "gte11"),
	},
	"help:shortcuts_opened": {},
	// The landing page (src/site/landing-analytics.js): which call to action was pressed, never a URL or copied text.
	"landing:cta_clicked": { target: oneOf(...LANDING_CTA_TARGETS) },
	"search:no_results": { surface: oneOf("assets", "outliner"), query_len: oneOf("1", "2-3", "4-8", "gte9") },
	// The update notice (src/update/update-telemetry.js): an install kind and buckets, never a version string or npm output.
	"update:notice_shown": { kind: oneOf("global", "npx"), behind: oneOf("patch", "minor", "major") },
	"update:clicked": { action: oneOf("update_now", "copy_command", "later", "dismiss", "release_notes", "restart"), kind: oneOf("global", "npx") },
	"update:restarted": { outcome: oneOf("ok", "timeout") },
	"update:finished": {
		outcome: oneOf("ok", "failed"), error_class: oneOf("none", "permission", "network", "node_version", "npm_missing", "other"), duration: long,
	},
	// Project events (src/domains/project-telemetry.js): a reason class, a result or a file kind, never a name, path or message.
	"project:save_failed": { reason: oneOf("missing_resources", "too_large", "permission", "disk_full", "deadline", "changed", "file_gone", "other") },
	"project:autosave": { result: oneOf("ok", "failed"), reason: oneOf("none", "quota", "blocked", "other") },
	"project:imported": { kind: oneOf("image", "mesh"), outcome: oneOf("ok", "failed") },
}))();

/** EVENT_PROPERTIES rows for the strict events defined here (app:session_ended keeps its own row). */
export const STRICT_EVENT_KEYS = /*#__PURE__*/ (() => Object.freeze({
	"app:friction_summary": FRICTION_SUMMARY_KEYS,
	...Object.fromEntries(Object.entries(SCHEMAS).map(([event, schema]) => [event, Object.keys(schema)])),
}))();

/** One app:session_checkpoint property: the friction buckets, its number, else the app:session_ended values. */
function sessionCheckpointPropAllowed(key, value) {
	if (key === "checkpoint_seq") return Number.isInteger(value) && value >= 1 && value <= CHECKPOINT_CAP;
	if (FRICTION_SUMMARY_KEYS.includes(key)) return key !== "active_time" && frictionPropAllowed(key, value);
	return sessionEndedPropAllowed(key, value);
}

/** (key, value) => allowed, for an event with a closed schema; null for every other event. */
export function strictPropValidator(event) {
	// app:session_started carries only session_id, checked like the one on app:session_ended.
	if (event === "app:session_ended" || event === "app:session_started") return sessionEndedPropAllowed;
	if (event === "app:session_checkpoint") return sessionCheckpointPropAllowed;
	if (event === "app:friction_summary") return frictionPropAllowed;
	const schema = SCHEMAS[event];
	return schema ? (key, value) => Object.hasOwn(schema, key) && schema[key](value) : null;
}
