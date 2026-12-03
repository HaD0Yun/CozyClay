// #1414: launch_host says what started this launch (installer, desktop, store or none), read on every launch from the
// launcher's own --via and COZYCLAY_DESKTOP, handed to the page in window.__COZYCLAY_RUNTIME__ and registered on every
// npm event. Hosted pages omit it.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchHostOf, resetCliLaunchForTests, sendCliLaunch, setTelemetryFirstLaunchSource, takeRuntimeTelemetryConfig } from "../bin/telemetry-state.mjs";
import { resolveAnalyticsRuntime } from "../src/analytics.js";

const cases = [
	["installer", { argv: ["--no-open", "--via", "installer"], env: {} }],
	["desktop", { argv: ["--no-open", "--via", "installer"], env: { COZYCLAY_DESKTOP: "1" } }],
	["store", { argv: ["--via=store", "--port", "5190"], env: {} }],
	["none", { argv: ["--port", "5190"], env: {} }],
];
for (const [expected, input] of cases) assert.equal(launchHostOf(input), expected, JSON.stringify(input));
assert.equal(launchHostOf({ argv: [], env: { COZYCLAY_DESKTOP: "1" } }), "desktop", "the desktop app with no --via");
assert.equal(launchHostOf({ argv: ["--via", "site"], env: {} }), "none", "a landing-page source is no host");
assert.equal(launchHostOf({ argv: ["--via", " Installer "], env: { COZYCLAY_DESKTOP: "0" } }), "installer", "case and spaces as the launcher reads them");
assert.equal(launchHostOf({ argv: ["--via", "store", "--via", "installer"], env: {} }), "installer", "the last --via wins");
assert.equal(launchHostOf({ argv: ["--via"], env: {} }), "none");
console.log("PASS launchHostOf: installer, desktop (wins over installer), store, none");

const directory = mkdtempSync(join(tmpdir(), "cozyclay-launch-host-"));
try {
	const stateFile = join(directory, "state.json");
	const take = launchHost => takeRuntimeTelemetryConfig(stateFile, { appVersion: "3.3.6", officialPackage: true, installKind: "npx", launchHost, env: {}, randomUUID: () => "018f0d66-3a4b-7c2d-8e9f-123456789abc" });
	// read per launch: a later launch from another host says its own, whatever the first launch stored as its source
	setTelemetryFirstLaunchSource(stateFile, "installer");
	assert.deepEqual(["installer", "desktop", "store", "none", "other", undefined].map(host => take(host).launchHost), ["installer", "desktop", "store", "none", "none", "none"]);
	const page = host => resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: { ...take(host), apiKey: "phc_test" } });
	for (const host of ["installer", "desktop", "store", "none"]) assert.equal(page(host).launchHost, host, `the page reads ${host}`);
	assert.equal(resolveAnalyticsRuntime({ env: { PROD: true }, origin: "http://127.0.0.1:5180", runtime: { ...take("store"), launchHost: "elsewhere", apiKey: "phc_test" } }).launchHost, "none", "an unknown value is none");
	const hosted = resolveAnalyticsRuntime({ env: { PROD: true, VITE_POSTHOG_KEY: "phc_hosted" }, origin: "https://cozyclay.org", runtime: null });
	assert.equal(hosted.launchHost, null, "hosted pages omit it");
	// cli:launched, the launcher's own event, carries it too
	const calls = [];
	resetCliLaunchForTests();
	await sendCliLaunch(take("store"), { fetchImpl: async (url, init) => { calls.push(JSON.parse(init.body)); return { ok: true }; }, platform: "linux", env: {} });
	assert.equal(calls[0]?.properties.launch_host, "store");
	resetCliLaunchForTests();
} finally {
	rmSync(directory, { recursive: true, force: true });
}
console.log("PASS launch_host reaches the runtime config, the page and cli:launched; hosted omits it");
