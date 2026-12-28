// app:session_checkpoint: the session summary sent when the page is hidden, so a page load that never
// unloads cleanly still reports its length and friction. Runs the real init and beacon path with only the
// build environment, the SDK transport and the clock replaced. Each module load is a fresh page load.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as friction from "../src/analytics-friction.js";
import { CHECKPOINT_CAP, CHECKPOINT_GAP_MS, CHECKPOINT_MIN_AGE_MS } from "../src/analytics-session.js";
import { sanitizeProps } from "../src/analytics.js";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const source = readFileSync(new URL("../src/analytics.js", import.meta.url), "utf8")
	.replace(/from "\.\/([a-z-]+\.js)"/g, (_match, file) => `from ${JSON.stringify(new URL(`../src/${file}`, import.meta.url).href)}`)
	.replace("import.meta.env", JSON.stringify({ PROD: true, VITE_POSTHOG_KEY: "test", VITE_APP_VERSION: "1.8.1" }))
	.replace('await import("posthog-js/dist/posthog-recorder")', "await Promise.resolve()")
	.replace('import("posthog-js")', "Promise.resolve({ default: globalThis.__analyticsSdkFixture })");
const realNow = Date.now;
let clock = 1_000_000;
Date.now = () => clock;
let loads = 0;

async function pageLoad({ telemetryEnabled = true } = {}) {
	const records = [], beacons = [], listeners = new Map();
	const runtime = { distribution: "npm", telemetryEnabled, installationId: telemetryEnabled ? "018f0d66-3a4b-7c2d-8e9f-123456789abc" : null,
		appVersion: "1.8.1", apiKey: "test", apiHost: "https://telemetry.invalid", internalQa: false, installKind: "npx", updateStatus: "latest" };
	let options, globals = {};
	const sdk = {
		init(_key, config) { options = config; },
		register(props) { globals = { ...globals, ...props }; },
		capture(event, props = {}) { const payload = options.before_send({ event, properties: { ...globals, ...props } }); if (payload) records.push(payload); },
		get_distinct_id: () => runtime.installationId,
		has_opted_out_capturing: () => false,
	};
	const document = { visibilityState: "visible" };
	const values = {
		localStorage: { getItem: () => null, setItem() {}, removeItem() {}, key: () => null, length: 0 },
		location: { origin: "http://127.0.0.1:5180", search: "", reload() {} },
		navigator: { platform: "MacIntel", doNotTrack: "0", sendBeacon(url, body) { beacons.push(body); return true; } },
		window: { addEventListener(name, handler) { listeners.set(name, handler); } },
		document,
		fetch: async () => ({ ok: false }),
		__COZYCLAY_RUNTIME__: runtime, __analyticsSdkFixture: sdk,
	};
	for (const [key, value] of Object.entries(values)) Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
	const module = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}#${++loads}`);
	await module.initAnalytics();
	const fire = (name) => listeners.get(name)?.();
	return {
		module, records, listeners, runtime,
		hide() { document.visibilityState = "hidden"; fire("visibilitychange"); },
		show() { document.visibilityState = "visible"; fire("visibilitychange"); },
		unload() { fire("pagehide"); fire("beforeunload"); },
		async sent() { return Promise.all(beacons.map(async (body) => JSON.parse(await body.text()))); },
	};
}

try {
	{
		friction.reset();
		const page = await pageLoad();
		const started = page.records.find(({ event }) => event === "app:session_started");
		assert.match(started.properties.session_id, UUID, "app:session_started carries the page-load id");
		clock += CHECKPOINT_MIN_AGE_MS;
		page.module.track("scene:loaded", { scene_source: "local" });
		page.hide();
		page.show();
		clock += CHECKPOINT_GAP_MS;
		friction.bump("search_empty");
		page.hide();
		const checkpoints = (await page.sent()).filter(({ event }) => event === "app:session_checkpoint");
		assert.deepEqual(checkpoints.map(({ properties }) => properties.checkpoint_seq), [1, 2], "hidden, visible, hidden: two checkpoints with rising numbers");
		for (const { properties } of checkpoints) assert.equal(properties.session_id, started.properties.session_id, "every checkpoint carries the start's id");
		assert.equal(checkpoints[0].properties.scenes_touched, 1);
		assert.equal(checkpoints[0].properties.search_empty, "0");
		assert.equal(checkpoints[1].properties.search_empty, "1", "the second checkpoint carries the friction counters at that moment");
		assert.equal(checkpoints[1].properties.duration_bucket, "1-5m");
		assert.equal(checkpoints[1].properties.distinct_id, page.runtime.installationId, "the checkpoint carries the installation id");
		assert.equal(checkpoints[1].properties.distribution, started.properties.distribution, "and the same global properties as the start row");
		assert.equal(checkpoints[1].properties.update_status, "latest");
		assert.equal(Object.hasOwn(checkpoints[1].properties, "active_time"), false, "duration_bucket is the session length; active_time would repeat it");
		const keys = Object.keys(checkpoints[1].properties);
		assert.equal(keys.some(key => key.endsWith("_edit_bucket")), false, "the old command bus no longer supplies edit counts");
		for (const key of [...friction.FRICTION_SUMMARY_KEYS.filter((key) => key !== "active_time"), "action_count_bucket"]) {
			assert.ok(keys.includes(key), `the checkpoint carries ${key}`);
		}
		page.unload();
		page.unload();
		const sent = await page.sent();
		const ended = sent.filter(({ event }) => event === "app:session_ended");
		assert.equal(ended.length, 1, "pagehide after a checkpoint sends app:session_ended once");
		assert.equal(ended[0].properties.session_id, started.properties.session_id, "the end row shares the checkpoints' id");
		assert.equal(sent.filter(({ event }) => event === "app:friction_summary").length, 1, "and app:friction_summary once");
		page.hide();
		assert.equal((await page.sent()).length, sent.length, "no checkpoint after the page has ended");
		console.log("PASS hidden, visible, hidden sends rising checkpoints with one id; pagehide then ends the session once with that id");
	}
	{
		friction.reset();
		const page = await pageLoad();
		page.hide();
		assert.equal((await page.sent()).length, 0, `no checkpoint in the first ${CHECKPOINT_MIN_AGE_MS} ms`);
		clock += CHECKPOINT_MIN_AGE_MS;
		page.hide();
		clock += CHECKPOINT_GAP_MS / 2;
		friction.bump("search_empty");
		page.hide();
		assert.equal((await page.sent()).length, 1, "no second checkpoint within the minimum gap");
		clock += CHECKPOINT_GAP_MS;
		page.hide();
		assert.equal((await page.sent()).length, 2, "past the gap a changed summary goes out");
		clock += CHECKPOINT_GAP_MS;
		page.show();
		page.hide();
		assert.equal((await page.sent()).length, 2, "no checkpoint when nothing changed since the last one");
		// A changed summary past the gap: only the visible state holds this one back.
		friction.bump("errors");
		page.show();
		assert.equal((await page.sent()).length, 2, "becoming visible sends nothing");
		page.hide();
		const sent = await page.sent();
		assert.equal(sent.length, 3, "the same summary goes out at the next hide");
		assert.equal(sent[2].properties.errors, "1");
		assert.equal(sent[2].properties.checkpoint_seq, 3, "a skipped hide uses no number");
		console.log("PASS no checkpoint early, within the gap, when nothing changed, or while visible");
	}
	{
		friction.reset();
		const page = await pageLoad();
		clock += CHECKPOINT_MIN_AGE_MS;
		for (let i = 0; i < CHECKPOINT_CAP + 5; i += 1) {
			friction.bump("errors");
			page.module.track("scene:created", { scene_source: "startup" });
			clock += CHECKPOINT_GAP_MS;
			page.hide();
			page.show();
		}
		const seqs = (await page.sent()).map(({ properties }) => properties.checkpoint_seq);
		assert.equal(seqs.length, CHECKPOINT_CAP, `at most ${CHECKPOINT_CAP} checkpoints per page load`);
		assert.deepEqual(seqs, Array.from({ length: CHECKPOINT_CAP }, (_, i) => i + 1));
		page.unload();
		assert.equal((await page.sent()).at(-2).event, "app:session_ended", "the cap never stops the end row");
		console.log(`PASS the cap holds at ${CHECKPOINT_CAP} checkpoints and the end row still goes out`);
	}
	{
		friction.reset();
		const off = await pageLoad({ telemetryEnabled: false });
		clock += CHECKPOINT_MIN_AGE_MS;
		off.hide();
		off.unload();
		assert.equal(off.records.length + (await off.sent()).length, 0, "opted out from the start: nothing is sent");
		const page = await pageLoad();
		clock += CHECKPOINT_MIN_AGE_MS;
		page.runtime.telemetryEnabled = false; // the user opts out during the session
		friction.bump("search_empty");
		page.hide();
		page.unload();
		assert.equal((await page.sent()).length, 0, "opted out during the session: no checkpoint and no end row");
		console.log("PASS opt-out sends no checkpoint and no end row");
	}
	{
		const id = "0192f0d6-3a4b-4c2d-8e9f-abcdefabcdef";
		const props = { session_id: id, checkpoint_seq: 3, duration_bucket: "5-15m", action_count_bucket: "4-10", scenes_touched: 2, search_empty: "4-5", long_task_max: "150-500", late_tick_ratio: "lt5" };
		assert.deepEqual(sanitizeProps("app:session_checkpoint", { ...props, active_time: "5-15m", pose_edit_bucket: "1-3", prompt: "private" }), props, "only the closed summary crosses");
		for (const [key, value] of [["checkpoint_seq", 0], ["checkpoint_seq", CHECKPOINT_CAP + 1], ["checkpoint_seq", "1"], ["session_id", "private"], ["search_empty", "1-3"], ["duration_bucket", "2m"], ["scenes_touched", 21]]) {
			assert.deepEqual(sanitizeProps("app:session_checkpoint", { [key]: value }), {}, `${key} = ${JSON.stringify(value)} is dropped`);
		}
		assert.deepEqual(sanitizeProps("app:session_started", { session_id: id, duration_bucket: "lt1m" }), { session_id: id }, "app:session_started carries only the id");
		assert.deepEqual(sanitizeProps("app:session_started", { session_id: "private" }), {});
		const privacy = readFileSync(new URL("../tools/dev/pages/privacy.html", import.meta.url), "utf8");
		const row = [...privacy.matchAll(/<tr><td>([^<]*)<\/td><td>([\s\S]*?)<\/td><\/tr>/g)].find((match) => match[1].split(/[\s,]+/).includes("app:session_checkpoint"));
		assert.ok(row, "the privacy page has an app:session_checkpoint row");
		for (const key of ["session_id", "checkpoint_seq", "duration_bucket", "action_count_bucket", "scenes_touched"]) assert.ok(row[2].includes(key), `the privacy row names ${key}`);
		console.log("PASS checkpoint and start properties are closed and disclosed");
	}
} finally {
	Date.now = realNow;
}
console.log("all session checkpoint checks PASS");
