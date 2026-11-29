// cli:launched (#1407): the launcher sends one anonymous event per run from Node, with the page's
// id and properties, never when telemetry is off, and a failed send never throws.
import assert from "node:assert/strict";
import { resetCliLaunchForTests, sendCliLaunch } from "../bin/telemetry-state.mjs";

const runtime = { telemetryEnabled: true, installationId: "5606550f-0000-4000-8000-000000000000", apiKey: "phc_test", apiHost: "https://r.cozyclay.org",
	appVersion: "3.3.6", installKind: "npx", launchHost: "desktop", internalQa: false, firstLaunch: true };
const calls = [];
const fetchImpl = async (url, init) => { calls.push({ url, init }); return { ok: true }; };

assert.equal(await sendCliLaunch(runtime, { fetchImpl, platform: "darwin", env: {} }), true);
assert.equal(calls.length, 1);
assert.equal(calls[0].url, "https://r.cozyclay.org/e/");
const body = JSON.parse(calls[0].init.body);
assert.equal(body.event, "cli:launched");
assert.equal(body.distinct_id, runtime.installationId);
assert.deepEqual({ ...body.properties }, { distribution: "npm", app_version: "3.3.6", origin_kind: "local", os: "macos", install_kind: "npx",
	launch_host: "desktop", internal_qa: false, first_launch: true, $process_person_profile: false });

assert.equal(sendCliLaunch(runtime, { fetchImpl }), null, "once per run");
resetCliLaunchForTests();
assert.equal(sendCliLaunch({ ...runtime, telemetryEnabled: false, installationId: null }, { fetchImpl }), null, "off sends nothing");
assert.equal(calls.length, 1);
resetCliLaunchForTests();
assert.equal(await sendCliLaunch(runtime, { fetchImpl: async () => { throw new Error("blocked"); }, env: {} }), false, "a failed send resolves false");
resetCliLaunchForTests();
assert.equal(sendCliLaunch(runtime, { fetchImpl, env: { GITHUB_ACTIONS: "true" } }), null, "never from a GitHub Actions runner");
assert.equal(sendCliLaunch({ ...runtime, installKind: "clone" }, { fetchImpl, env: {} }), null, "never from a source checkout");
assert.equal(calls.length, 1);
console.log("PASS cli:launched: one per run from Node, nothing when telemetry is off, failures never throw");
