// motion:run_finished (src/analytics-strict.js): one run of the motion tool, read at the tool boundary (motion-door.mjs
// turnMotionDoor) from what runMotion (motion-run.mjs) answered or threw. Closed values only: never the request, the
// spec, the clip or a message. Self-contained like turn-telemetry.mjs: minimal sidecar installs omit src/.

// The buckets of src/analytics-strict.js: bucketLong, motion:draft_compiled's frames, bucketFrictionCount.
const long = ms => (!(ms >= 10_000) ? "lt10s" : ms < 30_000 ? "10-30s" : ms < 60_000 ? "30-60s" : ms < 120_000 ? "1-2m" : ms < 300_000 ? "2-5m" : "gte5m");
const frames = n => (!(n >= 30) ? "lt30" : n <= 120 ? "30-120" : n <= 480 ? "121-480" : "gte481");
const count = n => { const c = Number.isFinite(n) ? Math.max(0, Math.floor(n)) : 0; return c <= 3 ? String(c) : c <= 5 ? "4-5" : c <= 10 ? "6-10" : "gte11"; };

/**
 * motionRunProps({ done, error, ms, stopped, scene }) -> the event's props (no turn_id: the turn's emitter adds it).
 * done: runMotion's answer (installed true: ok; installed false: refused, kept out), or error: what it threw (code
 * "aborted": cancelled; "studio": refused, the Studio refused the install; "upstream": the model or the proxy failed;
 * any other: failed, "other"). stopped: the run's signal was aborted (a stop on request): an answer that installed
 * nothing is then cancelled. scene: the install was kept out because another scene was open (motion-job.mjs code "scene").
 */
export function motionRunProps({ done = null, error = null, ms = NaN, stopped = false, scene = false }) {
	const base = { duration: long(ms) };
	if (!error && done?.installed === true) return { outcome: "ok", ...base, ...clipOf(done) };
	if (!error) return { outcome: stopped ? "cancelled" : "refused", reason: stopped ? "aborted" : scene ? "scene" : "kept", ...base, ...clipOf(done) };
	const code = error?.code;
	if (code === "aborted") return { outcome: "cancelled", reason: "aborted", ...base };
	if (code === "studio") return { outcome: "refused", reason: "studio", ...base };
	return { outcome: "failed", reason: code === "upstream" ? "upstream" : "other", ...base };
}

/**
 * reportedRun({ report, signal, exclusive }, start) -> start(held, signal), the run's promise unchanged, and report(props) once
 * when it settles. held: exclusive (the motion door's install holder, or undefined) watched for the kept-out "scene"
 * code; signal: the run's own signal (stopped: aborted by then). A failing report never touches the run.
 */
export function reportedRun({ report = null, signal = null, exclusive }, start) {
	const startedAt = Date.now();
	let scene = false;
	const held = exclusive && (install => exclusive(install).catch(error => { if (error?.code === "scene") scene = true; throw error; }));
	const told = ran => { try { report?.(motionRunProps({ ...ran, ms: Date.now() - startedAt, stopped: Boolean(signal?.aborted), scene })); } catch { /* advisory */ } };
	const ran = start(held || undefined, signal);
	Promise.resolve(ran).then(done => told({ done }), error => told({ error }));
	return ran;
}

// A Missing line that says nothing is missing ("none", "nothing", "-").
const NOTHING = /^(?:none|nothing|no|n\/a|-)?[.!]?$/i;
// the clip's length and the characters it animated, when the run compiled one; and of a run that answered, what its
// writer did (motion-run.mjs): compiles, the model calls it made (counts.modelCalls), the engine's rows its last compile
// left (rowsLeft), whether its report named something missing, and whether it edited a kept motion (kept) or wrote a new one
const clipOf = done => ({ ...(done?.frames > 0 ? { frames: frames(done.frames) } : {}), ...(Array.isArray(done?.characterIds) ? { characters: count(done.characterIds.length) } : {}),
	...(Number.isFinite(done?.compiles) ? { compiles: count(done.compiles) } : {}), ...(Number.isFinite(done?.counts?.modelCalls) ? { model_calls: count(done.counts.modelCalls) } : {}),
	...(Number.isFinite(done?.rowsLeft) ? { rows_left: count(done.rowsLeft) } : {}),
	...(done && typeof done === "object" ? { missing_reported: typeof done.missing === "string" && !NOTHING.test(done.missing.trim()), edit: Boolean(done.kept) } : {}) });
