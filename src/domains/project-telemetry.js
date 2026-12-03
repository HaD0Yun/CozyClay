// The project events the scene, object and undo domains send: scene:loaded, project:save_failed,
// project:autosave, project:imported and edit:redone. Closed values only: a reason class, a result,
// a file kind. Never a project or scene name, a path, an error message or a scene's content.
import { track } from "../analytics.js";
import { admit } from "../analytics-friction.js";
import { sceneSourceAllowed } from "../analytics-values.js";

// scene:loaded is one open by a person or an agent. Three guards keep a loop from sending it: the same
// scene opened again from the same source within SCENE_REPEAT_MS is the same open (each repeat restarts
// the wait), at most SCENE_LOADS_PER_MINUTE leave in one minute, and at most SCENE_LOADS_PER_SESSION in
// one page load. Before these guards, two Studio tabs of one origin could hand the scene document back
// and forth through localStorage without end, and every hand-over sent a row; an installation sent up to
// 1,366 rows a minute.
export const SCENE_REPEAT_MS = 10_000;
export const SCENE_LOADS_PER_MINUTE = 20;
export const SCENE_LOADS_PER_SESSION = 200;
const MINUTE_MS = 60_000;
const SAVE_FAILURES_PER_SESSION = 10;
const AUTOSAVE_PER_SESSION = 10;
const IMPORTS_PER_SESSION = 20;
const REDOS_PER_SESSION = 20;

let send = track;
let clock = () => Date.now();
let last = null, windowAt = -Infinity, inWindow = 0, autosaveLast = null;

/** scene:loaded for one open of scene `sceneId`. `source` null: a document applied from elsewhere (another
 * tab, the Workflow), which this tab did not open; nothing is sent, as for a source the allowlist does
 * not name (analytics-values.js). True when the event left. */
export function noteSceneLoaded(sceneId, source) {
	try {
		if (!sceneSourceAllowed("scene:loaded", source)) return false;
		const at = clock();
		if (last && last.id === sceneId && last.source === source && at - last.at < SCENE_REPEAT_MS) {
			last.at = at;
			return false;
		}
		last = { id: sceneId, source, at };
		if (at - windowAt >= MINUTE_MS) { windowAt = at; inWindow = 0; }
		if (inWindow >= SCENE_LOADS_PER_MINUTE || !admit("scene:loaded", SCENE_LOADS_PER_SESSION)) return false;
		inWindow += 1;
		send("scene:loaded", { scene_source: source });
		return true;
	} catch {
		return false; // telemetry never affects an open
	}
}

// A Map, not an object: an error whose code or name is "constructor" or "toString" must read as "other".
const SAVE_REASONS = new Map([["missing-resources", "missing_resources"], ["resources-too-large", "too_large"],
	["NotAllowedError", "permission"], ["SecurityError", "permission"], ["QuotaExceededError", "disk_full"],
	["TIMEOUT", "deadline"], ["STALE_TARGET", "changed"], ["NotFoundError", "file_gone"]]);

/** The closed class of a failed project save: its code, else its error name, else "other". */
export function saveFailureReason(error) {
	try {
		return SAVE_REASONS.get(error?.code) ?? SAVE_REASONS.get(error?.name) ?? "other";
	} catch {
		return "other";
	}
}

/** project:save_failed for a save that ended in an error (a closed picker is a cancel, not a failure). */
export function noteSaveFailed(error) {
	try {
		if (admit("project:save_failed", SAVE_FAILURES_PER_SESSION)) send("project:save_failed", { reason: saveFailureReason(error) });
	} catch { /* telemetry is advisory */ }
}

/** The closed class of a failed write to the browser's session cache. */
function autosaveReason(error) {
	const name = (() => { try { return error?.name; } catch { return null; } })();
	if (name === "QuotaExceededError") return "quota";
	return name === "SecurityError" ? "blocked" : "other";
}

/** project:autosave: the scene cache write that follows every edit. Its first result in a page load
 * leaves, then each change between ok and failed (or of the failure's class); a repeat of the same
 * result does not. */
export function noteAutosave(ok, error = null) {
	try {
		const props = ok ? { result: "ok", reason: "none" } : { result: "failed", reason: autosaveReason(error) };
		const key = `${props.result}|${props.reason}`;
		if (key === autosaveLast) return;
		autosaveLast = key;
		if (admit("project:autosave", AUTOSAVE_PER_SESSION)) send("project:autosave", props);
	} catch { /* telemetry is advisory */ }
}

/** project:imported: a picture or model file the user brought into the project (file picker or drop). */
export function noteImported(kind, ok) {
	try {
		if (kind !== "image" && kind !== "mesh") return;
		if (admit("project:imported", IMPORTS_PER_SESSION)) send("project:imported", { kind, outcome: ok ? "ok" : "failed" });
	} catch { /* telemetry is advisory */ }
}

/** edit:redone: the user's redo (key or menu) and what the bus answered. */
export function noteRedone(receipt) {
	try {
		const result = receipt?.ok === false ? "refused" : receipt?.status === "noop" ? "noop" : "done";
		if (admit("edit:redone", REDOS_PER_SESSION)) send("edit:redone", { result });
	} catch { /* telemetry is advisory */ }
}

/** Tests only: capture what is sent and drive the clock; returns the restore. */
export function projectTelemetrySeam({ capture = track, now = () => Date.now() } = {}) {
	const previous = [send, clock];
	send = capture; clock = now;
	last = null; windowAt = -Infinity; inWindow = 0; autosaveLast = null;
	return () => { [send, clock] = previous; last = null; windowAt = -Infinity; inWindow = 0; autosaveLast = null; };
}
