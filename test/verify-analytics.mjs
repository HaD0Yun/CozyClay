#!/usr/bin/env node
import assert from "node:assert/strict";
import * as analytics from "../src/analytics.js";
import { startExportAttempt } from "../src/export-attempt.js";
import * as friction from "../src/analytics-friction.js";
import { STRICT_EVENT_KEYS } from "../src/analytics-strict.js";
import * as search from "../src/search-friction.js";
import { exportMenuOpenedProps } from "../src/export-menu-telemetry.js";
import { REPLAY_OPTIONS, recordsReplay } from "../src/analytics-values.js";
import { readFileSync } from "node:fs";
import packageInfo from "../package.json" with { type: "json" };
import {
	bucketMs,
	scrubEventUrls,
	isOriginAllowed,
	normalizeOrigin,
	parseAllowlist,
	resolveAnalyticsRuntime,
	sanitizeProps,
	bucketCount,
	bucketProjectAge,
	bucketSessionDuration,
} from "../src/analytics.js";

assert.equal(normalizeOrigin("HTTPS://CozyClay.Org/"), "https://cozyclay.org");
assert.equal(normalizeOrigin("https://www.cozyclay.org.../"), "https://www.cozyclay.org");
assert.equal(normalizeOrigin("https://COZYCLAY.ORG:8443/"), "https://cozyclay.org:8443");

assert.deepEqual(parseAllowlist(), ["https://cozyclay.org", "https://www.cozyclay.org"]);
assert.deepEqual(
	parseAllowlist(" HTTPS://Preview.CozyClay.Org/ ,https://cozyclay.org... "),
	["https://preview.cozyclay.org", "https://cozyclay.org"],
);

const allowlist = parseAllowlist();
assert.equal(isOriginAllowed("https://cozyclay.org", allowlist), true);
assert.equal(isOriginAllowed("https://www.cozyclay.org", allowlist), true);
assert.equal(isOriginAllowed("https://evilcozyclay.org", allowlist), false);
assert.equal(isOriginAllowed("https://preview.cozyclay.org", allowlist), false);
assert.equal(isOriginAllowed("https://cozyclay.org.evil.example", allowlist), false);

assert.deepEqual(
	sanitizeProps("project:saved", {
		object_count_bucket: "1-3",
		shot_count_bucket: "0",
		prompt: "secret prompt",
		name: "private name",
		unknown: "discarded",
	}),
	{ object_count_bucket: "1-3", shot_count_bucket: "0" },
);
assert.deepEqual(
	sanitizeProps("scene:created", {
		scene_source: "quick start",
		path: "private",
		url: "https://private.example",
		file: "private.blend",
	}),
	{},
	"free text and hard-denied keys are never captured",
);
assert.deepEqual(sanitizeProps("motion:generate_blocked", { surface: "timeline", prompt: "private" }), {});

// The 2.x motion-generation funnel and the sample player have no emitter in
// 3.0: their events left the allowlist, so nothing can send them again.
const removedEvents = ["motion:generate_requested", "motion:preflight_blocked", "motion:preflight_passed", "motion:job_started", "motion:job_succeeded", "motion:job_failed", "motion:result_applied", "sample:played"];
for (const event of removedEvents) {
	assert.deepEqual(sanitizeProps(event, { surface: "timeline", backend: "hosted", request_id: "0123456789abcdef0123456789abcdef", from: "x" }), {}, `${event} is off the allowlist`);
}
for (const name of ["prompt_block_add", "shot_add", "shot_cut", "export_pose", "mcp_connected", "plan_view", "fal_motion_open"]) {
	assert.deepEqual(sanitizeProps("feature:used", { name }), {}, `never-called feature name ${name} is gone`);
}
assert.deepEqual(sanitizeProps("feature:used", { name: "pose_edit", prompt: "secret" }), { name: "pose_edit" });
assert.deepEqual(sanitizeProps("feature:used", { name: "private-feature" }), {});
assert.deepEqual(sanitizeProps("install:first_launch", { heard_from: "github" }), { heard_from: "github" });
assert.deepEqual(sanitizeProps("install:first_launch", { heard_from: "installer" }), { heard_from: "installer" });
assert.deepEqual(sanitizeProps("install:first_launch", { heard_from: "skip" }), {});
assert.equal(bucketCount(0), "0");
assert.equal(bucketCount(4), "4-10");
assert.equal(bucketSessionDuration(0), "lt1m");
assert.equal(bucketProjectAge(2 * 24 * 60 * 60 * 1000), "1-7d");

assert.equal(bucketMs(0), "lt1s");
assert.equal(bucketMs(999), "lt1s");
assert.equal(bucketMs(1000), "1-3s");
assert.equal(bucketMs(2999), "1-3s");
assert.equal(bucketMs(3000), "3-10s");
assert.equal(bucketMs(9999), "3-10s");
assert.equal(bucketMs(10000), "10-30s");
assert.equal(bucketMs(29999), "10-30s");
assert.equal(bucketMs(30000), "gte30s");

const scrubbedEvent = scrubEventUrls({
		event: "$pageview",
		properties: {
			$current_url: "https://cozyclay.org/app/?token=secret#pose=7",
			$referrer: "https://news.ycombinator.com/item?id=123",
			$referring_domain: "news.ycombinator.com",
			$pathname: "/app/",
			$set_once: {
				$initial_current_url: "https://cozyclay.org/app/?prompt=secret#pose=7",
				$initial_referrer: "https://search.example/?q=private",
				$initial_utm_source: "private-source",
				ph_keyword: "private search",
			},
			utm_source: "private-source",
			fbclid: "private-click-id",
		},
		$set_once: {
			$initial_current_url: "https://cozyclay.org/app/?token=secret",
			$initial_referrer: "https://search.example/?q=private",
			$initial_utm_campaign: "private-campaign",
			ph_keyword: "private search",
			$session_entry_url: "https://cozyclay.org/app/?token=secret",
			$session_entry_utm_source: "private-source",
		},
	});
assert.deepEqual(
	scrubbedEvent.properties,
	{
		$current_url: "https://cozyclay.org/app/",
		$referrer: "https://news.ycombinator.com/item",
		$referring_domain: "news.ycombinator.com",
		$pathname: "/app/",
		$set_once: {
			$initial_current_url: "https://cozyclay.org/app/",
			$initial_referrer: "https://search.example/",
		},
	},
	"URL tails, search terms, and campaign values never leave the browser",
);
assert.deepEqual(scrubbedEvent.$set_once, {
	$initial_current_url: "https://cozyclay.org/app/",
	$initial_referrer: "https://search.example/",
});
assert.equal(scrubEventUrls(null), null);

const installationId = "018f0d66-3a4b-7c2d-8e9f-123456789abc";
assert.deepEqual(
	resolveAnalyticsRuntime({
		env: { PROD: true, VITE_POSTHOG_KEY: "phc_hosted", VITE_POSTHOG_HOST: "https://r.cozyclay.org" },
		origin: "https://cozyclay.org",
		runtime: null,
	}),
	{
		kind: "enabled",
		distribution: "hosted",
		apiKey: "phc_hosted",
		apiHost: "https://r.cozyclay.org",
		appVersion: packageInfo.version,
		installationId: null,
		firstLaunch: false,
		firstLaunchHeardFrom: null,
		installKind: null,
		launchHost: null,
		originKind: "hosted",
		internalQa: false,
		updateStatus: null,
	},
);
{
	// #1321: session replay is the hosted studio only, never npm or the landing page.
	const hosted = resolveAnalyticsRuntime({ env: { PROD: true, VITE_POSTHOG_KEY: "phc_hosted" }, origin: "https://cozyclay.org", runtime: null });
	assert.equal(recordsReplay(hosted, false), true, "the hosted studio records replays");
	assert.equal(recordsReplay(hosted, true), false, "the landing page (lite) never records replays");
	assert.equal(recordsReplay({ kind: "enabled", distribution: "npm" }, false), false, "the npm package never records replays");
	assert.equal(recordsReplay({ kind: "disabled", reason: "opted out" }, false), false);
	assert.equal(REPLAY_OPTIONS.maskAllInputs, true);
	assert.equal(REPLAY_OPTIONS.maskTextSelector, ".agent-transcript");
	assert.equal(REPLAY_OPTIONS.recordBody, false);
	assert.equal(REPLAY_OPTIONS.recordHeaders, false);
}
const npmRuntime = {
	distribution: "npm",
	telemetryEnabled: true,
	installationId,
	appVersion: "1.5.0",
	apiKey: "phc_npm",
	apiHost: "https://r.cozyclay.org",
	firstLaunch: true,
};
const expectedNpmRuntime = {
	kind: "enabled",
	distribution: "npm",
	apiKey: "phc_npm",
	apiHost: "https://r.cozyclay.org",
	appVersion: "1.5.0",
	installationId,
	firstLaunch: true,
	firstLaunchHeardFrom: null,
	installKind: "npx",
	launchHost: "none",
	originKind: "local",
	internalQa: false,
	updateStatus: "unknown",
};
assert.deepEqual(
	resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: npmRuntime }),
	expectedNpmRuntime,
	"the official package can enable 127.0.0.1 with its injected runtime contract",
);
assert.deepEqual(
	resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://localhost:5180", runtime: npmRuntime }),
	expectedNpmRuntime,
	"the official package can enable localhost with its injected runtime contract",
);
assert.deepEqual(
	resolveAnalyticsRuntime({
		env: { PROD: true, VITE_POSTHOG_KEY: "phc_hosted" },
		origin: "http://127.0.0.1:5180",
		runtime: null,
	}),
	{ kind: "disabled", reason: "unapproved origin" },
	"a clone or preview cannot enable localhost by origin alone",
);
assert.deepEqual(
	resolveAnalyticsRuntime({
		env: { PROD: false, VITE_POSTHOG_KEY: "phc_hosted" },
		origin: "http://127.0.0.1:5180",
		runtime: {
			distribution: "npm",
			telemetryEnabled: true,
			installationId,
			appVersion: "1.5.0",
			apiKey: "phc_npm",
			apiHost: "https://r.cozyclay.org",
			firstLaunch: false,
		},
	}),
	{ kind: "disabled", reason: "not production" },
	"source development remains excluded even if a hostile page defines the global",
);
assert.deepEqual(
	resolveAnalyticsRuntime({
		env: { PROD: true },
		origin: "http://127.0.0.1:5180",
		runtime: {
			distribution: "npm",
			telemetryEnabled: false,
			installationId,
			appVersion: "1.5.0",
			apiKey: "phc_npm",
			apiHost: "https://r.cozyclay.org",
			firstLaunch: false,
		},
	}),
	{ kind: "disabled", reason: "opted out" },
);

assert.deepEqual(sanitizeProps("export:keyframe_pack", {
	entries: 6, source: "workflow", name: "private.zip", path: "/private", prompt: "secret",
}), { entries: 6, source: "workflow" }, "existing Workflow pack properties survive the export allowlist");
for (const entries of [-1, Infinity, NaN, "6", true]) {
	assert.deepEqual(sanitizeProps("export:keyframe_pack", { entries, source: "private" }), {});
}
assert.deepEqual(sanitizeProps("export:keyframe_pack", { entries: 0, source: "workflow" }), { entries: 0, source: "workflow" });

const descriptor = { export_kind: "video", format: "mp4", surface: "studio" };
function fixture(metadata = descriptor, captureOverride) {
	let clock = 100;
	const events = [];
	const attempt = startExportAttempt(metadata, {
		now: () => clock,
		capture: captureOverride ?? ((event, props) => events.push({ event, props })),
	});
	return { attempt, events, advance(ms) { clock += ms; } };
}
const success = fixture({ ...descriptor, filename: "private.mp4", prompt: "secret" });
assert.equal(success.events.length, 1);
assert.equal(success.events[0].event, "export:attempt_started");
assert.match(success.events[0].props.attempt_id, /^[a-f0-9]{32}$/);
assert.deepEqual(Object.keys(success.events[0].props).sort(), ["attempt_id", "export_kind", "format", "is_retry", "surface"]);
assert.equal(success.events[0].props.is_retry, false, "a first run is never a retry");
success.advance(3500);
success.attempt.succeed();
success.attempt.fail(new Error("late failure"));
success.attempt.succeed();
assert.deepEqual(success.events[1], {
	event: "export:attempt_succeeded",
	props: { ...success.events[0].props, duration_bucket: "3-10s" },
});
assert.equal(success.events.length, 2, "success suppresses all subsequent terminal calls");
assert.notEqual(fixture().events[0].props.attempt_id, success.events[0].props.attempt_id);

for (const [error, fallback, code, terminal] of [
	[Object.assign(new Error("private codec message"), { exportFailureCode: "unsupported_codec" }), "unknown", "unsupported_codec", "failed"],
	[Object.assign(new Error("private encode message"), { exportFailureCode: "encode_failed" }), "render_failed", "encode_failed", "failed"],
	[new Error("private render message"), "render_failed", "render_failed", "failed"],
	[new DOMException("private cancellation message", "AbortError"), "encode_failed", "aborted", "cancelled"],
	[{ exportFailureCode: "aborted" }, "unknown", "aborted", "cancelled"],
]) {
	const run = fixture();
	try {
		await Promise.reject(error);
	} catch (caught) {
		run.advance(1200);
		run.attempt.fail(caught, fallback);
	}
	run.attempt.fail(error);
	run.attempt.succeed();
	assert.equal(run.events.length, 2, `${code} emits exactly one terminal after async rejection`);
	assert.deepEqual(run.events[1], {
		event: `export:attempt_${terminal}`,
		props: { ...run.events[0].props, duration_bucket: "1-3s", failure_code: code, stage: "preparing", progress: "0" },
	});
}
assert.equal(analytics.exportFailureCode(new Error("unsupported codec encode failed aborted")), "unknown", "messages never determine classification");
assert.equal(analytics.exportFailureCode({ exportFailureCode: "private" }, "private"), "unknown");
assert.equal(analytics.exportFailureCode({ name: "AbortError", exportFailureCode: "encode_failed" }), "aborted");
const hostileError = new Proxy({}, { get() { throw new Error("property failure"); } });
assert.equal(analytics.exportFailureCode(hostileError, "render_failed"), "render_failed");

const lifecycleEvents = ["started", "succeeded", "failed", "cancelled"].map((result) => `export:attempt_${result}`);
const allProps = {
	attempt_id: "a".repeat(32), ...descriptor, duration_bucket: "1-3s", failure_code: "encode_failed",
	entries: 4, source: "workflow", filename: "private", url: "https://private", path: "/private", prompt: "secret", arbitrary: 1,
};
for (const event of lifecycleEvents) {
	const expected = { attempt_id: allProps.attempt_id, ...descriptor };
	if (event !== "export:attempt_started") expected.duration_bucket = "1-3s";
	if (event.endsWith("failed") || event.endsWith("cancelled")) expected.failure_code = "encode_failed";
	assert.deepEqual(sanitizeProps(event, allProps), expected);
	for (const key of Object.keys(expected)) {
		for (const unsafe of ["private", "https://private", "private text", 7, true, null, {}]) {
			assert.equal(Object.hasOwn(sanitizeProps(event, { [key]: unsafe }), key), false, `${event} rejects unsafe ${key}`);
		}
	}
}
for (const export_kind of ["video", "depth_video", "frame", "keyframe_pack"]) {
	for (const format of ["mp4", "png", "zip"]) {
		for (const surface of ["studio", "workflow", "embed"]) {
			const props = { export_kind, format, surface };
			assert.deepEqual(sanitizeProps("export:attempt_started", props), props);
		}
	}
}
for (const code of ["unsupported_codec", "encode_failed", "render_failed", "aborted", "unknown"]) {
	assert.deepEqual(sanitizeProps("export:attempt_failed", { failure_code: code }), { failure_code: code });
}
for (const duration of ["lt1s", "1-3s", "3-10s", "10-30s", "gte30s"]) {
	assert.deepEqual(sanitizeProps("export:attempt_succeeded", { duration_bucket: duration }), { duration_bucket: duration });
}
assert.deepEqual(sanitizeProps("export:video_succeeded", { format: "mp4", ...allProps }), { format: "mp4" });

// PR 0 hygiene: the storyboard, render-pass and OTIO flows, retries, the scene
// size, where a failed export stood, and where each saved file went.
for (const [export_kind, format] of [["storyboard", "png"], ["render_pass", "png"], ["otio", "otio"]]) {
	assert.deepEqual(sanitizeProps("export:attempt_started", { export_kind, format, surface: "studio" }), { export_kind, format, surface: "studio" });
}
assert.deepEqual(sanitizeProps("export:attempt_started", { is_retry: true, retry_of: "b".repeat(32), objects: "4-10" }), { is_retry: true, retry_of: "b".repeat(32), objects: "4-10" });
for (const [key, value] of [["is_retry", "true"], ["retry_of", "B".repeat(32)], ["retry_of", "private"], ["objects", 5], ["objects", "5"]]) {
	assert.deepEqual(sanitizeProps("export:attempt_started", { [key]: value }), {}, `attempt_started rejects ${key}=${value}`);
}
for (const stage of ["preparing", "encoding", "finalizing", "handoff"]) {
	for (const progress of ["0", "1-25", "26-50", "51-75", "76-99"]) {
		for (const event of ["export:attempt_failed", "export:attempt_cancelled"]) assert.deepEqual(sanitizeProps(event, { stage, progress }), { stage, progress });
	}
}
for (const [key, value] of [["stage", "mux"], ["progress", "100"], ["progress", 50]]) assert.deepEqual(sanitizeProps("export:attempt_failed", { [key]: value }), {});
assert.deepEqual(sanitizeProps("export:attempt_succeeded", { stage: "encoding", progress: "0" }), {}, "only a stopped export carries stage and progress");
for (const method of ["workspace", "download"]) {
	for (const reason of ["none", "unsupported", "no_workspace", "permission", "write_failed"]) {
		assert.deepEqual(sanitizeProps("export:saved", { method, reason, name: "private.png", path: "/private" }), { method, reason });
	}
}
assert.deepEqual(sanitizeProps("export:saved", { method: "folder", reason: "no-workspace" }), {}, "export:saved values are closed");
{
	const events = [];
	const capture = (event, props) => events.push({ event, props });
	const request = Object.freeze({ kind: "video" });
	const first = startExportAttempt({ ...descriptor, objects: 5, request }, { capture });
	first.note("preparing", { stage: "depth", completedFrames: 4, frameCount: 4 });
	first.note("encoding", { completedFrames: 3, frameCount: 10 });
	first.fail(new Error("private encode message"), "encode_failed");
	const retry = startExportAttempt({ ...descriptor, objects: 5, request }, { capture });
	retry.note("encoding", { completedFrames: 10, frameCount: 10 });
	retry.note("finalizing", { stage: "mux" });
	retry.note("failed", { completedFrames: 0, frameCount: 10 });
	retry.fail(new DOMException("private", "AbortError"));
	const fresh = startExportAttempt({ ...descriptor, request: Object.freeze({ kind: "video" }) }, { capture });
	fresh.note("finalizing", { stage: "download" });
	fresh.fail(new Error("private handoff"), "unknown");
	const [firstStart, firstEnd, retryStart, retryEnd, freshStart, freshEnd] = events;
	assert.equal(firstStart.props.objects, "4-10", "a numeric scene size crosses only as its bucket");
	assert.deepEqual([firstEnd.event, firstEnd.props.stage, firstEnd.props.progress], ["export:attempt_failed", "encoding", "26-50"]);
	assert.equal(Object.hasOwn(firstStart.props, "request"), false, "the request identity never crosses");
	assert.deepEqual([retryStart.props.is_retry, retryStart.props.retry_of], [true, firstStart.props.attempt_id], "the same request again is a retry of its last attempt");
	assert.deepEqual([retryEnd.event, retryEnd.props.stage, retryEnd.props.progress], ["export:attempt_cancelled", "finalizing", "76-99"], "terminal phases do not move the stop point");
	assert.deepEqual([freshStart.props.is_retry, Object.hasOwn(freshStart.props, "retry_of")], [false, false], "a new request is not a retry");
	assert.equal(freshEnd.props.stage, "handoff", "the download step is the handoff stage");
	const handed = startExportAttempt(descriptor, { capture });
	handed.note("preparing", { completedFrames: 1, frameCount: 2 });
	handed.fail(new Error("private"), "unknown", 1);
	assert.deepEqual([events.at(-1).props.stage, events.at(-1).props.progress], ["handoff", "26-50"], "a file already handed off ends the run in handoff");
}
console.log("PASS export retries, scene size, stop stage/progress, new export kinds and export:saved values");

// PR F: the friction counter module. Closed buckets, caps, and no-op detection.
{
	friction.reset();
	assert.deepEqual([0, 1, 2, 3, 4, 5, 6, 10, 11, 500, -1, NaN].map(friction.bucketFrictionCount), ["0", "1", "2", "3", "4-5", "4-5", "6-10", "6-10", "gte11", "gte11", "0", "0"]);
	assert.equal(friction.bump("private_counter"), false, "an unknown counter name is ignored");
	for (const n of [0, -2, NaN, Infinity]) assert.equal(friction.bump("errors", n), false, `bump rejects n=${n}`);
	for (let i = 0; i < 12; i += 1) friction.bump("errors");
	friction.noteLongTask(60); friction.noteLongTask(2400); friction.noteLongTask(-5); friction.noteLongTask("90");
	friction.noteTick(1, 10); friction.noteTick(4, 10); friction.noteTick(5, 2); friction.noteTick(1.5, 3);
	const snap = friction.snapshot();
	assert.deepEqual([snap.errors, snap.long_tasks, snap.long_task_max, snap.late_tick_ratio, snap.search_empty], ["gte11", "2", "gte2000", "20-50", "0"]);
	assert.deepEqual(Object.keys(snap).sort(), friction.FRICTION_SUMMARY_KEYS.filter((key) => key !== "active_time").sort(), "the snapshot is exactly the summary keys");
	assert.deepEqual(sanitizeProps("app:friction_summary", { active_time: "5-15m", ...snap }), { active_time: "5-15m", ...snap }, "every snapshot value passes the validator");
	for (const [key, value] of [["active_time", "lt1s"], ["errors", 12], ["errors", "12"], ["long_task_max", 2400], ["late_tick_ratio", "30"], ["refusal_text", "x"], ["undos", "1-3"]]) {
		assert.deepEqual(sanitizeProps("app:friction_summary", { [key]: value }), {}, `friction summary rejects ${key}=${value}`);
	}
	// A detector's own event is capped per session; the counter keeps counting.
	const admitted = [];
	for (let i = 0; i < 5; i += 1) { friction.bump("search_empty"); admitted.push(friction.admit("search:no_results", 2)); }
	assert.deepEqual(admitted, [true, true, false, false, false], "past its cap a detector stops emitting");
	assert.equal(friction.snapshot().search_empty, "4-5", "the counter still counts what the cap held back");
	assert.equal(friction.admit("ui:other", 0), false, "a zero cap admits nothing");
	friction.reset();
	assert.ok(Object.values(friction.snapshot()).every((value) => value === "0" || value === "lt50"), "reset clears counters, caps and maxima");
	assert.equal(friction.admit("search:no_results", 2), true, "reset clears the caps too");
	friction.reset();
	// Long tasks: feature-detected, a no-op where the browser lacks them.
	assert.equal(friction.observeLongTasks(undefined), false, "no PerformanceObserver is a no-op");
	class NoLongTask { static supportedEntryTypes = ["mark"]; observe() { throw new Error("unexpected observe"); } }
	assert.equal(friction.observeLongTasks(NoLongTask), false, "a PerformanceObserver without longtask is a no-op");
	class Throws { static get supportedEntryTypes() { throw new Error("hostile"); } }
	assert.equal(friction.observeLongTasks(Throws), false, "a throwing detector is a no-op");
	let feed;
	class LongTasks { static supportedEntryTypes = ["longtask"]; constructor(callback) { feed = callback; } observe(options) { assert.deepEqual(options, { type: "longtask" }); } }
	assert.equal(friction.observeLongTasks(LongTasks), true);
	feed({ getEntries: () => [{ duration: 70 }, { duration: 620 }] });
	assert.deepEqual([friction.snapshot().long_tasks, friction.snapshot().long_task_max], ["2", "500-2000"], "observed long tasks feed the counters");
	assert.equal(friction.observeLongTasks(LongTasks), true, "the observer installs once");
	friction.reset();
}
console.log("PASS friction counters: closed buckets, per-event caps, validator, and feature-detected long tasks");

// Removed execution and UI hooks must never forward payloads.
for (const event of ["agent:prompt_sent", "agent:tool_executed", "mcp:tool_executed", "workflow:started"]) {
	assert.equal(Object.hasOwn(analytics.EVENT_PROPERTIES, event), false);
	assert.deepEqual(sanitizeProps(event, { tool_name: "other", code: "TARGET_BUSY", turn_id: "a".repeat(32) }), {});
}
// export:menu_opened: surface, a synchronous WebCodecs check and the shot count
// bucket; nothing else leaves.
{
	const encoder = { VideoEncoder: class {}, VideoFrame: class {} };
	const shots = [{}, {}, {}, {}, {}];
	assert.deepEqual(exportMenuOpenedProps({ shots }, encoder),
		{ surface: "studio", webcodecs: true, shots: "4-10" });
	assert.deepEqual(exportMenuOpenedProps({ shots: shots.slice(0, 2) }, {}),
		{ surface: "studio", webcodecs: false, shots: "1-3" }, "no VideoEncoder reads false");
	assert.deepEqual(exportMenuOpenedProps({ shots: undefined }, { VideoEncoder: class {} }),
		{ surface: "studio", webcodecs: false, shots: "0" }, "VideoEncoder without VideoFrame is not WebCodecs");
	const props = exportMenuOpenedProps({ shots }, encoder);
	assert.deepEqual(sanitizeProps("export:menu_opened", { ...props, mode: "animation", shot_id: "s1", name: "Private" }), props, "only the closed properties pass");
	assert.deepEqual(STRICT_EVENT_KEYS["export:menu_opened"], ["surface", "webcodecs", "shots"]);
	for (const [key, value] of [["surface", "workflow"], ["mode", "film"], ["webcodecs", "true"], ["shots", 5], ["shots", "2"]]) {
		assert.deepEqual(sanitizeProps("export:menu_opened", { [key]: value }), {}, `export:menu_opened rejects ${key}=${value}`);
	}
	console.log("PASS export:menu_opened closed props: surface, webcodecs, shots bucket");
}
{
	friction.reset();
	const valid = {
		"search:no_results": { surface: "outliner", query_len: "4-8" },
	};
	for (const [event, props] of Object.entries(valid)) {
		assert.deepEqual(sanitizeProps(event, { ...props, key: "z", query: "private", name: "Private" }), props, `${event} keeps only its closed values`);
	}
	for (const props of [{ surface: "private" }, { query_len: 2 }]) assert.deepEqual(sanitizeProps("search:no_results", props), {});
	assert.deepEqual(sanitizeProps("help:shortcuts_opened", { from: "menu", key: "?" }), {}, "help:shortcuts_opened carries nothing");
	assert.deepEqual(STRICT_EVENT_KEYS["help:shortcuts_opened"], []);
	// search:no_results: 1 s stable, once per query, 3 per surface per session.
	assert.deepEqual([1, 2, 3, 4, 8, 9, 40].map(search.bucketQueryLength), ["1", "2-3", "2-3", "4-8", "4-8", "gte9", "gte9"]);
	let timers = new Map(), nextTimer = 1;
	const searchSent = [];
	const restoreSearch = search.searchFrictionSeam({ track: (event, props) => searchSent.push({ event, props }), set: (run, ms) => { timers.set(nextTimer, { run, ms }); return nextTimer++; }, clear: (id) => timers.delete(id) });
	const fire = () => { for (const [id, { run }] of [...timers]) { timers.delete(id); run(); } };
	search.watchNoResults("assets", "")(); search.watchNoResults("assets", "   "); search.watchNoResults("timeline", "abc");
	assert.equal(timers.size, 0, "an empty query or an unknown surface watches nothing");
	const cancel = search.watchNoResults("assets", "chai");
	assert.equal([...timers.values()][0].ms, 1000);
	cancel();
	assert.equal(timers.size, 0, "a query changed (or results back) within 1 s sends nothing");
	search.watchNoResults("assets", "figure", () => false); fire();
	assert.equal(searchSent.length, 0, "a matching tile hides the shared empty note");
	search.watchNoResults("outliner", "  my private sofa  "); fire();
	assert.deepEqual(searchSent.splice(0), [{ event: "search:no_results", props: { surface: "outliner", query_len: "gte9" } }], "only the trimmed length leaves");
	for (let i = 0; i < 4; i += 1) { search.watchNoResults("assets", "zz"); fire(); }
	assert.equal(searchSent.splice(0).length, 3, "3 per surface per session");
	assert.equal(friction.snapshot().search_empty, "4-5", "the search_empty counter counts every empty search");
	restoreSearch();
	friction.reset();
}
assert.deepEqual(sanitizeProps("export:blocking_frame_succeeded", { ...allProps, format: "png" }), { format: "png" });

// Cast events (#653): closed values only, never a name or prompt; a scene:created
// previs_mode from an older caller is dropped.
assert.deepEqual(sanitizeProps("scene:created", { scene_source: "ui", previs_mode: "animation" }), { scene_source: "ui" });
assert.deepEqual(sanitizeProps("scene:created", { scene_source: "new_project", cast_style: "rig" }), { scene_source: "new_project", cast_style: "rig" });
for (const event of ["storyboard:panel_created", "storyboard:panel_stylized"]) assert.deepEqual(sanitizeProps(event, { source: "agent", outcome: "ok" }), {}, `${event} is no longer an event`);
const previsContracts = {
	"cast:proxy_added": { key: "surface", good: ["assets", "agent", "mcp"], bad: ["studio", "private", true, 1, null] },
};
for (const [event, { key, good, bad }] of Object.entries(previsContracts)) {
	for (const value of good) assert.deepEqual(sanitizeProps(event, { [key]: value }), { [key]: value }, `${event} keeps ${key}=${value}`);
	for (const value of bad) assert.deepEqual(sanitizeProps(event, { [key]: value }), {}, `${event} rejects ${key}=${String(value)}`);
	assert.deepEqual(
		sanitizeProps(event, { [key]: good[0], caption: "A man opens the door", name: "Panel 1", prompt: "secret", text: "x", shot_id: "shot-1", character_id: "c1", count: 3 }),
		{ [key]: good[0] },
		`${event} drops captions, names, prompts and ids`,
	);
	assert.deepEqual(sanitizeProps(event, { caption: "A man opens the door" }), {}, `${event} with only a caption sends nothing`);
}
for (const export_kind of ["ai_reference"]) {
	assert.deepEqual(sanitizeProps("export:attempt_started", { export_kind }), { export_kind }, `export_kind ${export_kind}`);
}
// workflow_send and the cclayproject format had no exporter left (the contract named values nothing sent).
assert.deepEqual(sanitizeProps("export:attempt_started", { format: "cclayproject" }), {}, "format cclayproject is no longer sent");
for (const export_kind of ["contact_sheet", "panel_pack", "animatic", "animation_project", "workflow_send"]) {
	assert.deepEqual(sanitizeProps("export:attempt_started", { export_kind }), {}, `export_kind ${export_kind} is no longer sent`);
}
assert.deepEqual(sanitizeProps("export:attempt_started", { export_kind: "panel pack" }), {});

// Sculpt mode (#739): one sculpt_run per ended run; closed outcome, bounded numbers.
const sculptRunContracts = {
	outcome: { good: ["done", "cancelled", "failed"], bad: ["score", "idle", "private", true, 1, null] },
	rounds: { good: [0, 1, 3], bad: [-1, 1.5, 11, "2", true, null] },
	final_iou: { good: [0, 0.5, 0.95, 1], bad: [-0.1, 1.2, NaN, "0.9", true, null] },
	duration_ms: { good: [0, 1200, 180000], bad: [-1, Infinity, "100", true, null] },
	had_target: { good: [true, false], bad: ["true", 1, null] },
};
for (const [key, { good, bad }] of Object.entries(sculptRunContracts)) {
	for (const value of good) assert.deepEqual(sanitizeProps("sculpt_run", { [key]: value }), { [key]: value }, `sculpt_run keeps ${key}=${value}`);
	for (const value of bad) assert.deepEqual(sanitizeProps("sculpt_run", { [key]: value }), {}, `sculpt_run rejects ${key}=${String(value)}`);
}
assert.deepEqual(sanitizeProps("sculpt_run", { final_iou: 0.9449, duration_ms: 1234.6, recipe: {}, sculpt_id: "obj-1", name: "Snorlax" }), { final_iou: 0.94, duration_ms: 1235 });
assert.equal(analytics.sculptRunTelemetry({ stage: "score", round: 1, iou: 0.8, elapsedMs: 10 }), null);
assert.deepEqual(
	analytics.sculptRunTelemetry({ stage: "done", round: 2, iou: 0.9449, elapsedMs: 61234.4 }, { hadTarget: true }),
	{ outcome: "done", rounds: 2, final_iou: 0.94, duration_ms: 61234, had_target: true },
);
assert.deepEqual(
	analytics.sculptRunTelemetry({ stage: "failed", round: 0, iou: null, elapsedMs: 900 }),
	{ outcome: "failed", rounds: 0, duration_ms: 900, had_target: false },
);

const privacyHtml = readFileSync(new URL("../tools/dev/pages/privacy.html", import.meta.url), "utf8");
for (const event of removedEvents) assert.equal(privacyHtml.includes(event), false, `the privacy page no longer lists ${event}`);
console.log("PASS removed motion-generation and sample events stay off the allowlist and the privacy page");
const shippedPrivacyHtml = readFileSync(new URL("../privacy/index.html", import.meta.url), "utf8");
assert.ok(shippedPrivacyHtml.includes(privacyHtml.split("\n---\n")[1].trimEnd()), "the shipped privacy body matches its source disclosure");
// The SDK has a closed list. The launcher, its tool counts and the automatic page view have their own emitters.
const allowed = [...Object.keys(analytics.EVENT_PROPERTIES), "cli:launched", "agent:tools_used", "$pageview"].sort();
const privacyDoc = readFileSync(new URL("../docs/privacy.md", import.meta.url), "utf8");
const listed = cells => [...cells].flatMap(([, value]) => value.replaceAll("\x60", "").split(/,\s*/)).sort();
assert.deepEqual(listed(privacyHtml.matchAll(/<tr><td>([^<]+)<\/td>/g)), allowed, "the published table matches the event list");
assert.deepEqual(listed(privacyDoc.matchAll(/^\| (\x60[^|]+\x60) \|/gm)), allowed, "the developer table matches the event list");
const exportDisclosure = new Map();
for (const row of privacyHtml.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr>/g)) {
	const cells = [...row[1].matchAll(/<td\b[^>]*>([\s\S]*?)<\/td>/g)].map((cell) => cell[1].replace(/<[^>]*>/g, " "));
	for (const event of cells[0]?.match(/\bexport:[a-z_]+\b/g) ?? []) {
		exportDisclosure.set(event, new Set(cells[1]?.match(/\b[a-z][a-z0-9_]*\b/g) ?? []));
	}
}
assert.deepEqual([...exportDisclosure.keys()].sort(), [
	...lifecycleEvents, "export:keyframe_pack", "export:video_succeeded", "export:blocking_frame_succeeded", "export:saved", "export:menu_opened",
].sort(), "the disclosure event tokens match the export contract");
for (const property of STRICT_EVENT_KEYS["export:menu_opened"]) {
	assert.ok(exportDisclosure.get("export:menu_opened").has(property), `export:menu_opened discloses ${property}`);
}
for (const event of [...lifecycleEvents, "export:keyframe_pack"]) {
	for (const property of Object.keys(sanitizeProps(event, allProps))) {
		assert.ok(exportDisclosure.get(event).has(property), `${event} discloses schema token ${property}`);
	}
}
for (const failure_code of ["unsupported_codec", "encode_failed", "render_failed", "aborted", "unknown"]) {
	assert.ok(exportDisclosure.get("export:attempt_failed").has(failure_code), `disclosed failure enum includes ${failure_code}`);
}

for (const capture of [() => { throw new Error("transport failed"); }, async () => { throw new Error("async transport failed"); }]) {
	const run = fixture(descriptor, capture);
	assert.doesNotThrow(() => run.attempt.succeed());
	assert.doesNotThrow(() => run.attempt.fail(hostileError));
}
const clockEvents = [];
const brokenClock = startExportAttempt(descriptor, {
	now() { throw new Error("clock unavailable"); },
	capture(event, props) { clockEvents.push({ event, props }); },
});
assert.doesNotThrow(() => brokenClock.succeed());
assert.equal(clockEvents.length, 2, "clock failure does not lose pairing");
assert.equal(clockEvents[1].props.duration_bucket, "lt1s");
const cryptoDescriptor = Object.getOwnPropertyDescriptor(globalThis, "crypto");
try {
	Object.defineProperty(globalThis, "crypto", { configurable: true, get() { throw new Error("random unavailable"); } });
	const run = fixture();
	assert.doesNotThrow(() => run.attempt.succeed());
	assert.doesNotThrow(() => run.attempt.fail(new Error("export error")));
	assert.deepEqual(run.events, [], "without a secure random ID telemetry is omitted rather than affecting export");
} finally {
	Object.defineProperty(globalThis, "crypto", cryptoDescriptor);
}
const performanceDescriptor = Object.getOwnPropertyDescriptor(globalThis, "performance");
try {
	Object.defineProperty(globalThis, "performance", { configurable: true, get() { throw new Error("global clock unavailable"); } });
	const events = [];
	const attempt = startExportAttempt(descriptor, { capture(event, props) { events.push({ event, props }); } });
	assert.doesNotThrow(() => attempt.fail(new Error("render failure"), "render_failed"));
	assert.equal(events.length, 2, "a throwing global clock cannot prevent the terminal event");
	assert.equal(events[1].props.duration_bucket, "lt1s");
	assert.equal(events[1].props.failure_code, "render_failed");
} finally {
	Object.defineProperty(globalThis, "performance", performanceDescriptor);
}
try {
	Object.defineProperty(globalThis, "crypto", {
		configurable: true, value: { getRandomValues() { throw new Error("random generation failed"); } },
	});
	const run = fixture();
	assert.doesNotThrow(() => run.attempt.fail(new Error("render failure"), "render_failed"));
	assert.deepEqual(run.events, [], "a throwing random generator cannot block export error handling");
} finally {
	Object.defineProperty(globalThis, "crypto", cryptoDescriptor);
}
// Drain rejected capture promises without timers; any unhandled rejection fails Node.
await Promise.resolve();
console.log("PASS export lifecycle pairing, async failure/cancellation, durations and duplicate suppression");
console.log("PASS export allowlists, legacy payloads and analytics failure noninterference");
console.log("PASS disclosure event/schema tokens and global clock/random failure noninterference");

assert.deepEqual(sanitizeProps("craft:first_edit", { edit_kind: "pose_edit", definition_version: 3, prompt: "private" }), { edit_kind: "pose_edit", definition_version: 3 });
// Retired editor events cannot send their former fields or free text.
for (const event of ["playground:first_edit", "survey:use_case"]) {
	assert.ok(!Object.hasOwn(analytics.EVENT_PROPERTIES, event));
	assert.deepEqual(sanitizeProps(event, { edit_kind: "pose_edit", definition_version: 2, prompt: "private" }), {});
}

// The camera tutorial was removed: its events carry no properties any more,
// its feature name is gone, and the privacy table no longer lists them.
for (const event of ["tutorial:started", "tutorial:step_entered", "tutorial:step_completed", "tutorial:completed", "tutorial:dismissed"]) {
	assert.deepEqual(sanitizeProps(event, { surface: "studio", tutorial_version: 1, start_source: "query", step_kind: "fly", elapsed_bucket: "1-3s" }), {}, `${event}: off the allow-list`);
	assert.equal(privacyHtml.includes(event), false, `${event}: not disclosed`);
}
assert.deepEqual(sanitizeProps("feature:used", { name: "camera_tutorial" }), {}, "camera_tutorial is no longer a feature name");
console.log("PASS removed tutorial events stay off the allow-list and the privacy table");

// Run the real init/capture/unload path with only the build environment and
// SDK transport replaced. Each module load is a fresh browser/CLI restart.
const runtimeSource = readFileSync(new URL("../src/analytics.js", import.meta.url), "utf8");
const runtimeGlobals = ["localStorage", "location", "navigator", "window", "fetch", "__COZYCLAY_RUNTIME__", "__cozyclayAnalytics", "__analyticsSdkFixture"];
const savedGlobals = runtimeGlobals.map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]);
let runtimeFixtureId = 0;
async function runtimeFixture({
	runtime = { distribution: "npm", telemetryEnabled: true, installationId, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", internalQa: false, installKind: "npx" },
	origin = "http://127.0.0.1:5180", search = "", store = new Map(),
	env = { PROD: true, VITE_POSTHOG_KEY: "test", VITE_APP_VERSION: "1.8.1" },
	dnt = false, beacon = true, sync, sessionId = "0192f0d6-3a4b-7c2d-8e9f-abcdefabcdef", early,
	update = () => ({ ok: false }), // the launcher's GET /__cozyclay/update answer (#1415)
} = {}) {
	const records = [], beacons = [], requests = [];
	const listeners = new Map();
	let options, globals = {}, optedOut = false, distinctId;
	const sdk = {
		init(_key, config) { options = config; distinctId = config.bootstrap?.distinctID ?? `hosted-${runtimeFixtureId}`; },
		register(props) { globals = { ...globals, ...props }; },
		capture(event, props = {}) {
			if (this.has_opted_out_capturing()) return;
			const payload = options.before_send({ event, properties: { ...globals, ...props, distinct_id: distinctId } });
			if (payload) records.push(payload);
		},
		get_distinct_id() { return distinctId; },
		get_session_id() { return sessionId; },
		has_opted_out_capturing() { return optedOut || dnt; },
		opt_out_capturing() { optedOut = true; },
		opt_in_capturing() { optedOut = false; },
	};
	const values = {
		localStorage: {
			getItem: (key) => store.get(key) ?? null,
			setItem: (key, value) => store.set(key, value),
			removeItem: (key) => store.delete(key),
			key: (i) => [...store.keys()][i],
			get length() { return store.size; },
		},
		location: { origin, search, reload() {} },
		navigator: { platform: "MacIntel", doNotTrack: dnt ? "1" : "0",
			...(beacon ? { sendBeacon(url, body) { beacons.push({ url, body }); return true; } } : {}),
		},
		window: { addEventListener(name, handler) { listeners.set(name, handler); } },
		fetch: async (url, init) => {
			requests.push({ url, init });
			if (url === "/__cozyclay/telemetry") {
				if (sync) return sync(url, init);
				const telemetryEnabled = JSON.parse(init.body).enabled;
				return { ok: true, json: async () => ({ ...runtime, telemetryEnabled, installationId: telemetryEnabled ? runtime.installationId : null }) };
			}
			if (url === "/__cozyclay/update") return update(init);
			if (url === "/__cozyclay/first-launch") return { ok: true };
			return { ok: false };
		},
		__COZYCLAY_RUNTIME__: runtime, __analyticsSdkFixture: sdk,
	};
	for (const [key, value] of Object.entries(values)) Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
	const source = runtimeSource
		// A data: module cannot resolve analytics.js's relative imports itself.
		.replace(/from "\.\/([a-z-]+\.js)"/g, (_match, file) => `from ${JSON.stringify(new URL(`../src/${file}`, import.meta.url).href)}`)
		.replace("import.meta.env", JSON.stringify(env))
		.replace('await import("posthog-js/dist/posthog-recorder")', "await Promise.resolve()")
		.replace('import("posthog-js")', "Promise.resolve({ default: globalThis.__analyticsSdkFixture })");
	const module = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}#${++runtimeFixtureId}`);
	const ready = module.initAnalytics();
	early?.(module); // what the studio sends at mount, while the SDK is still loading
	await ready;
	await Promise.resolve(); // settle the resolved health probe, never a timing wait
	return {
		module, records, beacons, requests, store, sdk, options, listeners,
		async unload() {
			listeners.get("pagehide")?.();
			listeners.get("beforeunload")?.();
			return Promise.all(beacons.map(async ({ body }) => JSON.parse(await body.text())));
		},
	};
}
try {
	const globalKeys = ["distribution", "origin_kind", "install_kind", "launch_host", "app_version", "internal_qa", "os"];
	const cohortFixtures = [];
	for (const internalQa of [false, true]) {
		for (const distribution of ["npm", "hosted"]) {
			const run = await runtimeFixture({
				...(distribution === "hosted" ? { runtime: null, origin: "https://cozyclay.org", search: internalQa ? "?internal_qa=1" : "" }
					: { runtime: { distribution, telemetryEnabled: true, installationId, apiKey: "test", appVersion: "1.8.1", apiHost: "https://telemetry.invalid", installKind: "global", launchHost: "store", internalQa } }),
			});
			run.module.track("scene:loaded", { scene_source: "local", internal_qa: !internalQa, distribution: "forged", prompt: "private" });
			const [ended] = await run.unload();
			assert.equal(run.beacons.length, 2, "pagehide plus beforeunload sends each end event exactly once");
			assert.match(ended.properties.session_id, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/, `${distribution} session end carries a random page-load id`);
			assert.notEqual(ended.properties.session_id, "0192f0d6-3a4b-7c2d-8e9f-abcdefabcdef", "not the SDK session id, which outlives a reload on the hosted site (#1415)");
			for (const record of run.records) {
				assert.equal(record.properties.internal_qa, internalQa, "every capture carries the declared marker, never event-supplied overrides");
				// #1414: what started the launch rides on every npm event; hosted pages have no launcher
				assert.equal(record.properties.launch_host, distribution === "npm" ? "store" : undefined, `${distribution} launch_host`);
				for (const key of globalKeys) assert.equal(ended.properties[key], record.properties[key], `${distribution} beacon/capture parity: ${key}`);
				assert.equal(ended.properties.distinct_id, record.properties.distinct_id);
				assert.equal(Object.hasOwn(record.properties, "prompt"), false);
			}
			assert.equal(run.options.bootstrap?.isIdentifiedID, distribution === "npm" ? false : undefined);
			cohortFixtures.push(...run.records);
		}
	}
	{
		const run = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", env: { PROD: true, VITE_POSTHOG_KEY: "test" } });
		run.module.track("scene:loaded", { scene_source: "local" });
		const [ended] = await run.unload();
		assert.equal(run.records.at(-1).properties.app_version, packageInfo.version, "a hosted build without VITE_APP_VERSION registers the package version");
		assert.equal(ended.properties.app_version, packageInfo.version, "the hosted beacon carries the same app_version");
		console.log("PASS hosted builds fall back to the package version for app_version");
	}
	{
		const run = await runtimeFixture();
		const before = run.records.length;
		run.module.track("private:unlisted", { scene_source: "local" });
		run.module.track("motion:compile_private", {});
		assert.equal(run.records.length, before, "an event the allowlist does not name is dropped, not sent with empty props");
		run.module.track("scene:loaded", { scene_source: "local" });
		assert.equal(run.records.at(-1).event, "scene:loaded", "allowlisted events still send");
		const [ended] = await run.unload();
		assert.deepEqual(sanitizeProps("app:session_ended", { session_id: "private session" }), {}, "a malformed session id is dropped by the validator");
		assert.equal(typeof ended.properties.session_id, "string");
		assert.equal(ended.properties.action_count_bucket, "1-3", "dropped events do not count as actions");
		assert.equal(ended.properties.scenes_touched, 1);
		assert.deepEqual(sanitizeProps("app:session_ended", { duration_bucket: "1-3s", scenes_touched: 21, action_count_bucket: "lt1m", pose_edit_bucket: 2, distinct_id: "x" }), {},
			"session end values are its own closed buckets and a capped count");
		console.log("PASS allowlist gate drops unlisted events; session end goes through the validator with session_id");
	}
	{
		// #1364: the first project is made at mount, before the SDK has loaded. Its event used to be dropped.
		const run = await runtimeFixture({ early: (module) => {
			module.track("scene:created", { scene_source: "startup", prompt: "private" });
			module.track("private:unlisted", { scene_source: "startup" });
		} });
		const events = run.records.map((record) => record.event);
		assert.equal(events.filter((event) => event === "scene:created").length, 1, "an event sent while the SDK loads arrives once, not zero times and not twice");
		assert.ok(events.indexOf("scene:created") > events.indexOf("$pageview"), "and it arrives after the SDK's own first events");
		assert.deepEqual(run.records.find((record) => record.event === "scene:created").properties.scene_source, "startup");
		assert.equal(Object.hasOwn(run.records.find((record) => record.event === "scene:created").properties, "prompt"), false, "the held event still goes through the validator");
		assert.equal(events.includes("private:unlisted"), false, "the allowlist still gates what waits");
		const [ended] = await run.unload();
		assert.equal(ended.properties.scenes_touched, 1, "the held event counts toward the session like any other");
		const off = await runtimeFixture({ runtime: { distribution: "npm", telemetryEnabled: false, installationId: null, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", internalQa: false, installKind: "npx" },
			early: (module) => module.track("scene:created", { scene_source: "startup" }) });
		assert.equal(off.records.length, 0, "with telemetry off nothing waits and nothing is sent");
		console.log("PASS an event sent while the SDK loads is delivered once it has; telemetry off still sends nothing");
	}
	{
		friction.reset();
		const run = await runtimeFixture();
		friction.noteLongTask(180);
		// Every error counts, including repeats the app:error signature dedupe does not send again.
		for (let i = 0; i < 2; i += 1) run.listeners.get("error")({ error: new TypeError("private"), filename: "http://127.0.0.1:5180/src/App.jsx", lineno: 3, colno: 4 });
		run.listeners.get("error")({ message: "ResizeObserver loop limit exceeded" });
		assert.equal(run.records.filter(({ event }) => event === "app:error").length, 1, "one app:error per signature");
		assert.equal(run.records.find(({ event }) => event === "app:error").properties.locale, "en", "app:error carries the UI locale (#1046)");
		run.module.track("app:friction_summary", { active_time: "lt1m", undos: "private" });
		const [ended, summary] = await run.unload();
		assert.equal(ended.event, "app:session_ended");
		assert.equal(ended.properties.action_count_bucket, "0", "app:friction_summary is passive and never counts as an action");
		assert.equal(summary.event, "app:friction_summary");
		assert.equal(summary.properties.distinct_id, ended.properties.distinct_id);
		assert.equal(summary.properties.distribution, ended.properties.distribution, "the summary carries the same global properties");
		const { distinct_id: _id, distribution: _d, app_version: _v, origin_kind: _o, os: _os, install_kind: _k, launch_host: _h, update_status: _u, internal_qa: _q,
			// The SDK's own per-event keys, which the beacon now carries too (see the block after the update events).
			$process_person_profile: _p, $session_id: _s, ...counters } = summary.properties;
		assert.deepEqual(counters, {
			active_time: ended.properties.duration_bucket,
			refusals_ui: "0", refusals_agent: "0", edits: "0", undos: "0", rage_clicks: "0", dead_clicks: "0",
			errors: "2", search_empty: "0", long_tasks: "1", long_task_max: "150-500", late_tick_ratio: "0",
		}, "the end beacon sends the session's counters as closed buckets");
		friction.reset();
		console.log("PASS app:friction_summary rides the end beacon, validated, passive, with active_time = the session duration bucket");
	}
	{
		const run = await runtimeFixture();
		run.module.track("update:notice_shown", { kind: "global", behind: "minor" });
		run.module.track("update:clicked", { action: "update_now", kind: "global" });
		run.module.track("update:finished", { outcome: "ok", error_class: "none", duration: "30-60s", version: "3.1.5" });
		const [ended] = await run.unload();
		const update = run.records.filter(({ event }) => event.startsWith("update:"));
		assert.deepEqual(update.map(({ event }) => event), ["update:notice_shown", "update:clicked", "update:finished"], "the update events are allowlisted");
		assert.equal(Object.hasOwn(update[2].properties, "version"), false, "never a version string");
		assert.equal(ended.properties.action_count_bucket, "0", "the update events are passive and never count as actions");
		console.log("PASS update:* events are allowlisted through STRICT_EVENT_KEYS and passive");
	}
	{
		// The unload beacons bypass the SDK, which adds $process_person_profile: false (person_profiles "never") and
		// $session_id to its own events. The beacon carried neither, so a beacon row could make a person profile by
		// itself and no beacon row joined its session. They now carry both, like every SDK row.
		const run = await runtimeFixture();
		run.module.track("scene:loaded", { scene_source: "local" });
		const sdkRow = run.records.at(-1);
		const beacons = await run.unload();
		assert.deepEqual(beacons.map(({ event }) => event), ["app:session_ended", "app:friction_summary"]);
		for (const beacon of beacons) {
			assert.equal(beacon.properties.$process_person_profile, false, `${beacon.event} makes no person profile`);
			assert.equal(beacon.properties.$session_id, run.sdk.get_session_id(), `${beacon.event} carries the SDK session id`);
			assert.equal(beacon.properties.distinct_id, sdkRow.properties.distinct_id);
		}
		const noSession = await runtimeFixture({ sessionId: null });
		const [ended] = await noSession.unload();
		assert.equal(Object.hasOwn(ended.properties, "$session_id"), false, "no SDK session id: the key is left out, never null");
		console.log("PASS unload beacons: no person profile and the SDK session id, as SDK events");
	}
	{
		// update_status was registered once, from the status the page was served with. A notice that a later poll
		// showed ("outdated") therefore left with update_status "latest".
		const run = await runtimeFixture({ runtime: { distribution: "npm", telemetryEnabled: true, installationId, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", internalQa: false, installKind: "global", updateStatus: "latest" } });
		run.module.track("scene:loaded", { scene_source: "local" });
		assert.equal(run.records.at(-1).properties.update_status, "latest");
		run.module.noteUpdateStatus("outdated");
		run.module.track("update:notice_shown", { kind: "global", behind: "minor" });
		assert.equal(run.records.at(-1).properties.update_status, "outdated", "the notice carries the status that showed it");
		run.module.noteUpdateStatus("unknown");
		run.module.noteUpdateStatus("private");
		const [ended] = await run.unload();
		assert.equal(ended.properties.update_status, "outdated", "the beacons carry it too; an unknown or odd status changes nothing");
		const hosted = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org" });
		hosted.module.noteUpdateStatus("outdated");
		hosted.module.track("scene:loaded", { scene_source: "local" });
		assert.equal(Object.hasOwn(hosted.records.at(-1).properties, "update_status"), false, "a hosted page has no launcher status to change");
		console.log("PASS update_status follows the launcher's later answer on every event after it");
	}
	{
		// app:error rows of 3.3.0 to 3.3.6 came without error_kind and error_source. describeError always sets both; the
		// gate now fills them for any caller that leaves them out, so no row can go without.
		assert.deepEqual(sanitizeProps("app:error", { error_type: "TypeError" }), { error_type: "TypeError", error_kind: "error", error_source: "unknown" });
		assert.deepEqual(sanitizeProps("app:error", { error_kind: "private", error_source: "elsewhere" }), { error_kind: "error", error_source: "unknown" });
		assert.deepEqual(sanitizeProps("app:error", { error_kind: "unhandled_rejection", error_source: "extension" }), { error_kind: "unhandled_rejection", error_source: "extension" }, "a caller's own closed values stay");
		// A caller that hands no property object at all is filled too; no other event gains a key this way.
		for (const none of [undefined, null, [], "text", 7]) assert.deepEqual(sanitizeProps("app:error", none), { error_kind: "error", error_source: "unknown" });
		assert.deepEqual(sanitizeProps("app:render_crash", null), {});
		const run = await runtimeFixture();
		for (const none of [null, [], "text"]) run.module.track("app:error", none);
		assert.deepEqual(run.records.slice(-3).map(({ properties }) => [properties.error_kind, properties.error_source]), Array(3).fill(["error", "unknown"]));
		const odd = new Proxy({}, { get() { throw new Error("private"); }, getPrototypeOf() { throw new Error("private"); } });
		run.listeners.get("unhandledrejection")({ reason: odd });
		run.listeners.get("error")({ error: null, filename: "chrome-extension://abc/content.js", lineno: 1, colno: 1 });
		await new Promise((resolve) => setTimeout(resolve, 0));
		const errors = run.records.filter(({ event }) => event === "app:error");
		assert.equal(errors.length, 5);
		for (const { properties } of errors) {
			assert.ok(["error", "unhandled_rejection"].includes(properties.error_kind), "error_kind on every row");
			assert.ok(["app", "extension", "external", "unknown"].includes(properties.error_source), "error_source on every row");
		}
		console.log("PASS app:error always carries error_kind and error_source");
	}
	{
		// A source checkout sends nothing (docs/privacy.md). The launcher's gate was once lost and checkouts sent rows
		// with install_kind "clone"; the page now refuses such a launch itself, whatever it is handed.
		const clone = { distribution: "npm", telemetryEnabled: true, installationId, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", internalQa: false, installKind: "clone", firstLaunch: true };
		assert.deepEqual(resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: clone }), { kind: "disabled", reason: "source checkout" });
		const run = await runtimeFixture({ runtime: clone });
		run.module.track("scene:created", { scene_source: "ui" });
		run.module.noteUpdateStatus("outdated");
		assert.deepEqual(await run.unload(), [], "no session-end beacon");
		assert.deepEqual(run.records, [], "no SDK row, not even the page view");
		assert.deepEqual(run.requests.filter(({ url }) => !String(url).startsWith("/__cozyclay/")), [], "no request leaves the launcher's own origin");
		assert.equal([...run.listeners.keys()].length, 0, "no error or unload listener is installed");
		console.log("PASS a source checkout sends nothing from the page: no SDK row, no beacon, no first-launch acknowledgement");
	}
	{
		// New closed project events.
		assert.deepEqual(sanitizeProps("project:save_failed", { reason: "permission", message: "private" }), { reason: "permission" });
		assert.deepEqual(sanitizeProps("project:save_failed", { reason: "C:/private" }), {});
		assert.deepEqual(sanitizeProps("project:autosave", { result: "failed", reason: "quota" }), { result: "failed", reason: "quota" });
		assert.deepEqual(sanitizeProps("project:imported", { kind: "mesh", outcome: "ok", name: "private.glb" }), { kind: "mesh", outcome: "ok" });
		assert.deepEqual(sanitizeProps("edit:redone", { result: "done" }), {});
		// scene_source was any short string without a space, so a name or a short path could ride in it. It is now
		// the three sources of a scene open and the three ways a scene is made, each on its own event.
		for (const source of ["local", "starter", "launch"]) {
			assert.deepEqual(sanitizeProps("scene:loaded", { scene_source: source }), { scene_source: source });
			assert.deepEqual(sanitizeProps("scene:created", { scene_source: source }), {}, `${source} is not a way a scene is made`);
		}
		for (const source of ["startup", "new_project", "ui"]) {
			assert.deepEqual(sanitizeProps("scene:created", { scene_source: source, cast_style: "rig" }), { scene_source: source, cast_style: "rig" });
			assert.deepEqual(sanitizeProps("scene:loaded", { scene_source: source }), {}, `${source} is not a source of an open`);
		}
		for (const source of ["Heist", "../x", "C:\\x", "mcp", "tutorial", "", 7, true, null]) {
			assert.deepEqual(sanitizeProps("scene:loaded", { scene_source: source }), {}, `scene:loaded rejects ${String(source)}`);
			assert.deepEqual(sanitizeProps("scene:created", { scene_source: source }), {}, `scene:created rejects ${String(source)}`);
		}
		console.log("PASS project:save_failed, project:autosave and project:imported are allowlisted with closed values; scene_source is closed");
	}
	{
		// #1415 item 1: the hosted SDK keeps its session id in localStorage, so a reload reused it and one id
		// named several app:session_ended rows. Each page load now sends one row with its own id.
		const hostedStore = new Map(), ids = [];
		for (let load = 0; load < 2; load += 1) {
			const run = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", store: hostedStore });
			run.listeners.get("pagehide")?.();
			run.listeners.get("pagehide")?.(); // a bfcache restore and a second hide
			run.listeners.get("beforeunload")?.();
			const sent = await Promise.all(run.beacons.map(async ({ body }) => JSON.parse(await body.text())));
			assert.deepEqual(sent.map(({ event }) => event), ["app:session_ended", "app:friction_summary"], "one end row of each per page load");
			ids.push(sent[0].properties.session_id);
		}
		assert.notEqual(ids[0], ids[1], "two page loads in one SDK session send two different session ids");
		console.log("PASS session end: one row per page load, with an id unique to the page load");
	}
	{
		// #1415 item 3: the served page carries the status cached when it was served ("unknown" before the
		// launch's first registry check lands); the launcher's answer replaces it before any event goes out.
		const answer = (body) => () => ({ ok: true, json: async () => body });
		const statusOf = async (options) => {
			const run = await runtimeFixture({ ...options, early: (module) => module.track("scene:created", { scene_source: "startup" }) });
			const [ended] = await run.unload();
			const started = run.records.find(({ event }) => event === "app:session_started");
			assert.equal(ended.properties.update_status, started.properties.update_status, "the end beacon carries the same status");
			assert.deepEqual(run.records.map(({ event }) => event), ["$pageview", "app:session_started", "scene:created"], "session_started keeps its place: nothing but the page view goes out before it");
			for (const record of run.records) assert.equal(record.properties.update_status, started.properties.update_status, `${record.event} carries the page load's one status`);
			return { status: started.properties.update_status, asked: run.requests.filter(({ url }) => url === "/__cozyclay/update").length };
		};
		const unknownRuntime = { distribution: "npm", telemetryEnabled: true, installationId, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", installKind: "npx", updateStatus: "unknown" };
		assert.deepEqual(await statusOf({ runtime: unknownRuntime, update: answer({ enabled: true, status: "outdated", latest: "9.0.0" }) }), { status: "outdated", asked: 1 });
		assert.deepEqual(await statusOf({ runtime: unknownRuntime, update: answer({ enabled: true, status: "latest", latest: "1.8.1" }) }), { status: "latest", asked: 1 });
		assert.deepEqual(await statusOf({ runtime: unknownRuntime, update: answer({ enabled: false, status: "unknown" }) }), { status: "unknown", asked: 1 }, "update checks off stay unknown");
		assert.deepEqual(await statusOf({ runtime: unknownRuntime, update: answer({ enabled: true, status: "unknown", latest: null }) }), { status: "unknown", asked: 1 }, "a registry that never answered stays unknown");
		assert.deepEqual(await statusOf({ runtime: unknownRuntime, update: () => { throw new Error("offline"); } }), { status: "unknown", asked: 1 });
		assert.deepEqual(await statusOf({ runtime: { ...unknownRuntime, updateStatus: "latest" } }), { status: "latest", asked: 0 }, "a known status asks nothing");
		const hosted = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org" });
		assert.equal(hosted.requests.some(({ url }) => url === "/__cozyclay/update"), false, "the hosted site never asks a launcher");
		console.log("PASS update_status follows the launcher's answer; unknown only when checks are off or the registry never answered");
	}
	{
		// #1408, from the page side: only a first launch that sent install:first_launch acknowledges it to the
		// launcher (src/first-launch-ack.js), after the analytics host answered.
		const firstRuntime = { distribution: "npm", telemetryEnabled: true, installationId, appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", installKind: "npx", firstLaunch: true };
		const run = await runtimeFixture({ runtime: firstRuntime });
		assert.equal(run.records.filter(({ event }) => event === "install:first_launch").length, 1);
		assert.deepEqual(run.requests.filter(({ url }) => url !== "/__cozyclay/update").map(({ url, init }) => [url, init.method ?? "GET"]),
			[["https://telemetry.invalid/", "GET"], ["/__cozyclay/first-launch", "POST"]], "the page confirms once, after sending the event");
		const later = await runtimeFixture({ runtime: { ...firstRuntime, firstLaunch: false } });
		assert.equal(later.requests.some(({ url }) => url === "/__cozyclay/first-launch"), false, "no confirmation without a first launch");
		const off = await runtimeFixture({ runtime: { ...firstRuntime, telemetryEnabled: false, installationId: null } });
		assert.equal(off.requests.some(({ url }) => url === "/__cozyclay/first-launch"), false, "nothing sent, nothing confirmed");
		console.log("PASS install:first_launch is confirmed to the launcher only after the page sent it");
	}
	const external = cohortFixtures.filter((row) => row.properties.internal_qa !== true);
	assert.equal(external.some((row) => row.properties.internal_qa === true), false);
	assert.ok(external.some((row) => row.properties.origin_kind === "local"), "unmarked localhost remains external");
	assert.ok(external.some((row) => row.properties.origin_kind === "hosted"));
	const firstPort = await runtimeFixture();
	const secondPort = await runtimeFixture({ origin: "http://127.0.0.1:5250" });
	assert.equal(firstPort.records[0].properties.distinct_id, secondPort.records[0].properties.distinct_id, "fresh SDK + another port retains the CLI anonymous ID");
	assert.equal(new Set([...firstPort.records, ...secondPort.records].map((row) => row.properties.distinct_id)).size, 1, "cohorts dedupe sessions and ports by distinct ID");
	const other = await runtimeFixture({ runtime: { distribution: "npm", telemetryEnabled: true, installationId: "018f0d66-3a4b-7c2d-8e9f-abcdefabcdef", apiKey: "test" } });
	assert.notEqual(other.records[0].properties.distinct_id, firstPort.records[0].properties.distinct_id, "unrelated installations are not merged");
	const hosted = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", search: "?internal_qa=1&prompt=private" });
	assert.equal(hosted.store.get("cozyclay.internalQa"), "1");
	const hostedRestart = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", store: hosted.store });
	assert.equal(hostedRestart.records[0].properties.internal_qa, true, "explicit hosted marker persists across reloads");
	const hostedOff = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", store: hosted.store, search: "?internal_qa=0" });
	assert.equal(hostedOff.records[0].properties.internal_qa, false);
	for (const search of ["?internal_qa=private", "?internal_qa=true", "?internal_qa=1&internal_qa=0"]) {
		const run = await runtimeFixture({ runtime: null, origin: "https://cozyclay.org", search });
		assert.equal(run.records[0].properties.internal_qa, false, "only an unambiguous explicit 1/0 can set the flag");
	}
	for (const input of [
		{ env: { PROD: false, VITE_POSTHOG_KEY: "test" } },
		{ runtime: null, origin: "https://unapproved.invalid" },
		{ runtime: null, origin: "https://cozyclay.org", env: { PROD: true } },
		{ runtime: null, origin: "https://cozyclay.org", store: new Map([["cozyclay.analyticsOptOut", "1"]]) },
		{ runtime: { distribution: "npm", telemetryEnabled: false, internalQa: true, installationId, apiKey: "test" } },
		{ dnt: true },
	]) {
		const run = await runtimeFixture({ ...input, search: "?internal_qa=1" });
		run.module.track("scene:created");
		await run.unload();
		assert.deepEqual(run.records, [], "internal marking cannot enable disabled telemetry");
		assert.deepEqual(run.beacons, [], "disabled telemetry never sends an end beacon, including SDK DNT");
	}
	for (const beacon of [true, false]) {
		const run = await runtimeFixture({ beacon });
		const initialCount = run.records.length;
		assert.equal(await run.module.setAnalyticsOptOut(true), true);
		run.module.track("scene:created");
		await run.unload();
		assert.equal(run.records.length, initialCount, "opt-out suppresses later captures");
		assert.equal(run.beacons.length, 0, "opt-out suppresses the direct end beacon");
		assert.equal(run.requests.filter(({ init }) => init?.keepalive).length, 0, "opt-out suppresses fallback fetch too");
	}
	{
		let finishSync;
		const syncResponse = new Promise((resolve) => { finishSync = resolve; });
		const run = await runtimeFixture({ sync: () => syncResponse });
		const initialCount = run.records.length;
		const disabling = run.module.setAnalyticsOptOut(true);
		run.module.track("scene:created");
		await run.unload();
		assert.equal(run.records.length, initialCount, "consent revocation applies while the CLI response is pending");
		assert.equal(run.beacons.length, 0, "closing during opt-out cannot leak a last beacon");
		finishSync({ ok: true, json: async () => ({ distribution: "npm", telemetryEnabled: false, installationId: null }) });
		assert.equal(await disabling, true);
	}
	for (const internalQa of ["true", 1, "private@example.com", {}]) {
		const run = await runtimeFixture({ runtime: { distribution: "npm", telemetryEnabled: true, installationId, apiKey: "test", internalQa } });
		assert.equal(run.records[0].properties.internal_qa, false, "runtime internal marker accepts only boolean true");
	}
	for (const invalidId of [null, "private@example.com", "not-a-random-id"]) {
		const run = await runtimeFixture({ runtime: { distribution: "npm", telemetryEnabled: true, installationId: invalidId, apiKey: "test" } });
		assert.deepEqual(run.records, [], "invalid CLI identity must not leak or silently fork into a per-session ID");
	}
	const fallback = await runtimeFixture({ beacon: false });
	await fallback.unload();
	const keepalive = fallback.requests.filter(({ init }) => init?.keepalive);
	assert.deepEqual(keepalive.map(({ init }) => JSON.parse(init.body).event), ["app:session_ended", "app:friction_summary"], "without sendBeacon each end event is one keepalive request");
	assert.equal(JSON.parse(keepalive[0].init.body).properties.distribution, "npm");
	console.log("PASS internal/external fixtures, restart identity, capture/beacon parity, opt-out and build policy");
} finally {
	for (const [key, descriptor] of savedGlobals) {
		if (descriptor) Object.defineProperty(globalThis, key, descriptor);
		else delete globalThis[key];
	}
}

console.log("all analytics checks PASS");
