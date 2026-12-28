#!/usr/bin/env node
// The editor's small stand-in for posthog-js (src/telemetry-client.js).
import assert from "node:assert/strict";
import { createTelemetryClient, browserFamily } from "../src/telemetry-client.js";
import { describeError, resolveAnalyticsRuntime, scrubEventUrls } from "../src/analytics.js";

const CHROME = "Mozilla/5.0 (Macintosh) AppleWebKit/537.36 Chrome/150.0.0.0 Safari/537.36";
function page({ stored = {}, navigator = {} } = {}) {
	const values = new Map(Object.entries(stored)), sent = [];
	return { sent, values, scope: {
		localStorage: { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, value) },
		location: { host: "cozyclay.org", pathname: "/app/", href: "https://cozyclay.org/app/?token=secret#x" },
		navigator: { userAgent: CHROME, ...navigator },
		fetch: async (url, { body }) => { sent.push({ url, ...JSON.parse(body) }); return { ok: true }; },
	} };
}
const config = { api_host: "https://r.example/", persistence: "localStorage", before_send: scrubEventUrls };
const key = "ph_phc_x_posthog";

// Someone the website's SDK already counted stays the same visitor, in the same session.
let at = 1_800_000_000_000;
const visitor = page({ stored: { [key]: JSON.stringify({ distinct_id: "known-visitor", $sesid: [at - 1000, "session-1", at - 5000], $device_id: "d", other: 1 }) } });
const client = createTelemetryClient({ scope: visitor.scope, now: () => at });
client.init("phc_x", config);
client.register({ distribution: "hosted" });
client.capture("studio:ready", { boot: "lt2s" });
const [event] = visitor.sent;
assert.equal(event.url, "https://r.example/e/");
assert.equal(event.api_key, "phc_x");
assert.deepEqual(event.properties, { distribution: "hosted", boot: "lt2s", distinct_id: "known-visitor", $session_id: "session-1", $process_person_profile: false,
	$host: "cozyclay.org", $pathname: "/app/", $current_url: "https://cozyclay.org/app/", $browser: "Chrome", $lib: "cozyclay-scene" });
assert.equal(JSON.parse(visitor.values.get(key)).other, 1, "the SDK's own fields stay for the website");
at += 31 * 60_000;
assert.match(client.get_session_id(), /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/, "half an hour away starts a new session");
assert.equal(parseInt(client.get_session_id().replaceAll("-", "").slice(0, 12), 16), at, "a UUID v7 carries its time");

const fresh = page();
const first = createTelemetryClient({ scope: fresh.scope });
first.init("phc_x", config);
const again = createTelemetryClient({ scope: fresh.scope });
again.init("phc_x", config);
assert.equal(again.get_distinct_id(), first.get_distinct_id(), "a new visitor is the same one after a reload");

for (const navigator of [{ webdriver: true }, { userAgent: CHROME.replace("Chrome/", "HeadlessChrome/") }, { doNotTrack: "1" }]) {
	const quiet = page({ navigator }), off = createTelemetryClient({ scope: quiet.scope });
	off.init("phc_x", config);
	off.capture("$pageview");
	assert.deepEqual(quiet.sent, []);
	assert.equal(off.has_opted_out_capturing(), true);
}
const local = page({ stored: {} }), npm = createTelemetryClient({ scope: local.scope });
npm.init("relay", { api_host: "/__cozyclay", persistence: "memory", bootstrap: { distinctID: "nobody" } });
npm.capture("$pageview");
assert.equal(local.sent[0].url, "/__cozyclay/e/");
assert.equal(local.values.size, 0, "an npm page stores nothing in the browser");
assert.equal(browserFamily(CHROME + " Edg/150"), "Microsoft Edge");

const relay = { distribution: "npm", telemetryEnabled: true, relay: true, apiHost: "/__cozyclay", appVersion: "4.0.0", installKind: "npx", launchHost: "desktop", firstLaunch: true };
const resolved = resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: relay });
assert.equal(resolved.kind, "enabled");
assert.equal(resolved.updateStatus, null, "the server says it");
assert.equal(resolveAnalyticsRuntime({ env: { PROD: true }, origin: "https://evil.example", runtime: relay }).kind, "disabled");
assert.equal(resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: { ...relay, telemetryEnabled: false } }).kind, "disabled");

const origin = "http://127.0.0.1:5180";
const thrown = stack => Object.assign(new TypeError("x"), { stack });
assert.equal(describeError({ error: thrown("TypeError: x\n    at frame (/scene/content.js:3:4)\n    at seek (" + origin + "/assets/index-a.js:1:2)") }, origin).error_source, "external", "the user's scene code");
assert.equal(describeError({ error: thrown("TypeError: x\n    at frame (blob:" + origin + "/1234:3:4)") }, origin).error_source, "external");
assert.equal(describeError({ error: thrown("TypeError: x\n    at seek (" + origin + "/assets/index-a.js:1:2)") }, origin).error_source, "app");
console.log("PASS the editor's telemetry client keeps the visitor, drops automation and Do Not Track, and strips URLs");
