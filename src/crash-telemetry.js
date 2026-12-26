// app:render_crash, app:gl_lost and app:gl_recovery: a white screen and a dead GPU
// context become countable and joinable to device:profile. Only closed values
// leave: the thrown value's type label (the app:error vocabulary, via
// describeError), the GL failure kind, how a lost context ended and a wait
// bucket, plus the studio UI locale (en, ko, zh, other) on a crash. Never a
// message, stack, component stack or file name.
import { describeError, initAnalytics, track } from "./analytics.js";
import { admit, bump } from "./analytics-friction.js";
import { uiLocale } from "./analytics-values.js";

const CRASHES_PER_SESSION = 2;
const GL_LOST_KINDS = new Set(["unavailable", "context_lost"]);

// A crash on the first render, or a missing WebGL at mount, comes before the
// analytics SDK has loaded; initAnalytics() is idempotent (main.jsx already
// started it), so waiting on it keeps those events instead of dropping them.
let send = (event, props) => {
	initAnalytics().then(() => track(event, props), () => {});
};

/** An error ErrorBoundary caught. React 19 does not re-dispatch a caught
 * render error to window "error", so app:error never sees it and the friction
 * `errors` counter moves here, not twice. */
export function reportRenderCrash(error) {
	if (import.meta.env?.VITE_THREE_NODE === "1") return;
	try {
		bump("errors");
		const props = { error_type: describeError({ error }).error_type, locale: uiLocale() };
		if (admit("app:render_crash", CRASHES_PER_SESSION)) send("app:render_crash", props);
	} catch {
		// Telemetry must never throw from inside the crash net.
	}
}

/** The stage's WebGL failed: "unavailable" at mount, "context_lost" later. Once per kind per session. */
export function reportGlLost(kind) {
	if (import.meta.env?.VITE_THREE_NODE === "1") return;
	try {
		if (GL_LOST_KINDS.has(kind) && admit(`app:gl_lost:${kind}`, 1)) send("app:gl_lost", { kind });
	} catch {
		// Telemetry must never affect the stage.
	}
}

const GL_OUTCOMES = new Set(["restored", "reloaded", "left"]);
/** The wait bucket from a lost context to its outcome (app:gl_recovery wait). */
export function glWaitBucket(ms) {
	if (!Number.isFinite(ms) || ms < 1000) return "lt1s";
	if (ms < 4000) return "1-4s";
	return ms < 15000 ? "4-15s" : "gte15s";
}

/** How a lost stage context ended (gl-context-recovery.jsx): up to 3 per outcome per session. */
export function reportGlRecovery(outcome, waitMs) {
	if (import.meta.env?.VITE_THREE_NODE === "1") return;
	try {
		if (GL_OUTCOMES.has(outcome) && admit(`app:gl_recovery:${outcome}`, 3)) send("app:gl_recovery", { outcome, wait: glWaitBucket(waitMs) });
	} catch {
		// Telemetry must never affect the stage.
	}
}

/** Tests only: capture what is sent; returns the restore. */
export function crashTelemetrySeam(capture) {
	const previous = send;
	send = capture;
	return () => { send = previous; };
}
