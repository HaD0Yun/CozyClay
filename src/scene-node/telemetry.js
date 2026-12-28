// What the scene editor counts, and when (docs/privacy.md). It answers four questions: how many people use the editor
// and for how long, where they stop (open, edit, export), what breaks, and what costs them time (refused actions,
// undos, clicks that do nothing). Closed values only: never a name, a path, a prompt, a message or anything of the scene.
import { bucketCount, bucketProjectAge, initAnalytics, track } from "../analytics.js";
import { admit, bump, noteInput } from "../analytics-friction.js";
import { bucketAge, CONTROL_IDS, REFUSAL_CODES } from "../analytics-strict.js";
import { ERROR_TYPE_VALUES } from "../analytics-values.js";

const FIRST_EDIT_VERSION = 3; // 3: the user's own change of the document in the 4.0 editor (2: 3.x command receipts)
const guarded = run => (...args) => { try { return run(...args); } catch { /* Telemetry never affects the editor. */ } };
// The first frame, a crash and a failed file can come before the client is set up.
const later = (event, props) => { initAnalytics().then(() => track(event, props), () => {}); };

/** Who is counted: this installation when its server says so (true), nobody under any other server (false), or a visitor of the hosted editor (null). */
export async function startTelemetry(counted) {
	try {
		if (counted === false) globalThis.__COZYCLAY_RUNTIME__ = { distribution: "npm", telemetryEnabled: false };
		if (counted) {
			const response = await fetch("/__cozyclay/analytics", { cache: "no-store" });
			globalThis.__COZYCLAY_RUNTIME__ = response.ok ? await response.json() : { distribution: "npm", telemetryEnabled: false };
		}
	} catch { globalThis.__COZYCLAY_RUNTIME__ = { distribution: "npm", telemetryEnabled: false }; }
	await initAnalytics();
	guarded(installClicks)();
}

/** The scene is on screen. A page opened in the background counts once someone looks at it. */
export const noteReady = guarded((ms = performance.now()) => {
	const boot = ms < 2000 ? "lt2s" : ms < 5000 ? "2-5s" : ms < 15_000 ? "5-15s" : "gte15s";
	const send = () => { if (admit("studio:ready", 1)) later("studio:ready", { boot }); };
	if (document.visibilityState !== "hidden") return send();
	document.addEventListener("visibilitychange", function seen() {
		if (document.visibilityState === "hidden") return;
		document.removeEventListener("visibilitychange", seen);
		send();
	});
});

// While an agent's steps run (scene_control), what changes is the agent's work and not the user's.
let agentSteps = 0;
export async function asAgent(run) {
	agentSteps++;
	try { return await run(); } finally { agentSteps--; }
}

/** Which part of the project differs: a scene's shots, characters or objects. */
function kindOf(before, after) {
	const id = after.activeSceneId, was = before.scenes?.find(row => row.id === id), is = after.scenes?.find(row => row.id === id);
	if (!was || !is) return "other";
	if (was.shotDocument !== is.shotDocument) return "shot";
	if (was.objects !== is.objects) return is.objects.length > was.objects.length ? "object_added" : "object";
	return was.stage?.characters !== is.stage?.characters || was.characters !== is.characters ? "pose" : "other";
}
const FIRST_KINDS = { shot: "shot_edit", object: "object_transform", object_added: "object_insert", pose: "pose_edit", other: "scene_edit" };
let editedAt = -Infinity;

/** One finished change of the project: a drag or a field counts once, however many steps it took. */
export const noteEdit = guarded((before, after) => {
	if (before === after || agentSteps) return;
	editedAt = Date.now();
	bump("edits");
	if (admit("craft:first_edit", 1)) track("craft:first_edit", { edit_kind: FIRST_KINDS[kindOf(before, after)], definition_version: FIRST_EDIT_VERSION });
});

export const noteUndo = guarded((before, after, via) => {
	if (agentSteps) return;
	bump("undos");
	if (!admit("edit:undone", 20)) return;
	const kind = before === after ? "other" : kindOf(before, after).replace("_added", "");
	track("edit:undone", { age: bucketAge(Date.now() - editedAt), kind, via: via === "menu" ? "menu" : "key", result: before === after ? "noop" : "done" });
});

/** An action the editor refused. The same refusal is sent three times a session at most; the summary counts them all. */
export const noteRefused = guarded((command, code) => {
	const origin = agentSteps ? "agent" : "ui", known = REFUSAL_CODES.includes(code) ? code : "other";
	bump("refusals_" + origin);
	if (admit(["studio:refused", command, known, origin].join(":"), 3)) track("studio:refused", { command, code: known, origin, phase: "commit" });
});

const typeOf = error => ERROR_TYPE_VALUES.has(error?.name) ? error.name : error instanceof Error ? "other" : "non_error";
export const noteSourceFailed = guarded((phase, error) => {
	if (admit("scene:source_failed:" + phase, 5)) later("scene:source_failed", { phase, error_type: typeOf(error) });
});

const SAVE_REASONS = new Map([["missing-resources", "missing_resources"], ["resources-too-large", "too_large"], ["NotAllowedError", "permission"],
	["SecurityError", "permission"], ["QuotaExceededError", "disk_full"], ["TIMEOUT", "deadline"], ["STALE_TARGET", "changed"], ["NotFoundError", "file_gone"]]);
export const noteSaved = guarded(document => {
	const scenes = document.scenes ?? [], sum = count => bucketCount(scenes.reduce((n, scene) => n + count(scene), 0));
	track("project:saved", { object_count_bucket: sum(scene => scene.objects?.length ?? 0), shot_count_bucket: sum(scene => scene.shotDocument?.shots?.length ?? 0) });
});
export const noteSaveFailed = guarded(error => {
	if (admit("project:save_failed", 10)) track("project:save_failed", { reason: SAVE_REASONS.get(error?.code) ?? SAVE_REASONS.get(error?.name) ?? "other" });
});
export const noteOpened = guarded(savedAt => track("project:opened", { age_bucket: bucketProjectAge(Date.now() - (savedAt ?? Date.now())) }));

let lastAutosave = null;
/** The copy kept beside the scene: its first result, then each change between kept and failed. */
export const noteAutosave = guarded(error => {
	const reason = !error ? "none" : error.name === "QuotaExceededError" ? "quota" : error.name === "SecurityError" ? "blocked" : "other";
	if (reason === lastAutosave) return;
	lastAutosave = reason;
	if (admit("project:autosave", 10)) track("project:autosave", { result: error ? "failed" : "ok", reason });
});

// Clicks: three fast ones on one control, or one that does nothing. Only a closed id of the control leaves.
const CONTROL = "button, [role=button], [role=tab], [role=menuitem], [data-fid], a[href]";
const AREAS = [[".topbar", "topbar"], [".viewport-titlebar", "toolbar"], ["#shell-outliner", "outliner"], ["#shell-details", "details"], [".dock, .bottom-dock", "dock"], [".main", "viewport"]];
function controlOf(element) {
	const id = element.closest("[data-fid]")?.dataset.fid ?? "";
	if (id.startsWith("tool_")) return "tool";
	return CONTROL_IDS.includes(id) ? id : AREAS.find(([selector]) => element.closest(selector))?.[1] ?? "other";
}
let changedAt = -Infinity, burst = null;
export const noteChange = () => { changedAt = performance.now(); };
function endBurst() {
	const { count = 0, control, at } = burst ?? {};
	clearTimeout(burst?.timer);
	burst = null;
	if (count < 3) return;
	bump("rage_clicks");
	if (admit("ui:rage_click:" + control, 2)) track("ui:rage_click", { control, clicks: count >= 6 ? "gte6" : count >= 4 ? "4-5" : "3", changed: changedAt >= at });
}
function noteDead(control, reason) {
	bump("dead_clicks");
	if (admit("ui:dead_click:" + control, 2)) track("ui:dead_click", { control, reason });
}
function clicked(event) {
	const element = event.button === 0 && event.target.closest?.(CONTROL);
	if (!element || event.target.closest("input, textarea, select, [contenteditable=true]")) return;
	const control = controlOf(element), at = performance.now();
	if (burst?.element === element && at - burst.at <= 1000 && Math.hypot(event.clientX - burst.x, event.clientY - burst.y) <= 24) burst.count++;
	else {
		endBurst();
		burst = { element, control, at, x: event.clientX, y: event.clientY, count: 1, timer: setTimeout(guarded(endBurst), 1000) };
	}
	if (element.closest(":disabled, [aria-disabled=true]")) return noteDead(control, "aria_disabled");
	const watch = new MutationObserver(noteChange);
	watch.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
	setTimeout(guarded(() => { watch.disconnect(); if (changedAt < at) noteDead(control, "no_effect"); }), 500);
}
let listening = false;
function installClicks() {
	if (listening) return;
	listening = true;
	for (const name of ["pointerdown", "keydown", "wheel"]) window.addEventListener(name, () => noteInput(), { capture: true, passive: true });
	window.addEventListener("pointerdown", guarded(clicked), true);
}
