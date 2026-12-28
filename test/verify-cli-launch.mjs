// cli:launched (#1407): the launcher sends one anonymous event per run from Node, with the page's
// id and properties, never when telemetry is off, and a failed send never throws.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { readTelemetryState, resetCliLaunchForTests, sendCliLaunch } from "../bin/telemetry-state.mjs";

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
	launch_host: "desktop", launch_entry: "studio", internal_qa: false, first_launch: true, update_status: "unknown", $process_person_profile: false });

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

// update_status: the launcher's cached answer the page also starts with, a closed value (docs: "on every npm event").
for (const [given, sent] of [["latest", "latest"], ["outdated", "outdated"], ["unknown", "unknown"], ["9.9.9", "unknown"], [undefined, "unknown"]]) {
	resetCliLaunchForTests();
	const seen = [];
	await sendCliLaunch({ ...runtime, updateStatus: given }, { fetchImpl: async (url, init) => { seen.push(JSON.parse(init.body)); return { ok: true }; }, env: {} });
	assert.equal(seen[0].properties.update_status, sent, `update_status ${given}`);
}
console.log("PASS cli:launched carries update_status");

// launch_entry: what served the page, a closed value.
for (const [given, sent] of [["studio", "studio"], ["serve", "serve"], ["mcp", "mcp"], ["elsewhere", "studio"], [undefined, "studio"]]) {
	resetCliLaunchForTests();
	const seen = [];
	await sendCliLaunch({ ...runtime, entry: given }, { fetchImpl: async (url, init) => { seen.push(JSON.parse(init.body)); return { ok: true }; }, env: {} });
	assert.equal(seen[0].properties.launch_entry, sent, `launch_entry ${given}`);
}
console.log("PASS cli:launched says what served the page");

// first_launch: true until one cli:launched saying so was accepted, even when the page never acknowledges
// install:first_launch (a blocked browser), so it cannot stay true on every launch.
const dir = mkdtempSync(join(tmpdir(), "cc-cli-launch-")), stateFile = join(dir, "state.json");
try {
	const run = async (answer) => {
		resetCliLaunchForTests();
		const seen = [];
		const ok = await sendCliLaunch(runtime, { fetchImpl: async (url, init) => { seen.push(JSON.parse(init.body)); return answer(); }, env: {}, stateFile, now: () => "2026-12-01T00:00:00.000Z" });
		return { ok, firstLaunch: seen[0]?.properties.first_launch };
	};
	assert.deepEqual(await run(() => { throw new TypeError("blocked"); }), { ok: false, firstLaunch: true });
	assert.deepEqual(await run(() => ({ ok: false })), { ok: false, firstLaunch: true }, "a refused send is not a receipt");
	assert.deepEqual(await run(() => undefined), { ok: false, firstLaunch: true }, "an answer that is no response resolves false: the call is never awaited, so it must not reject");
	assert.equal(readTelemetryState(stateFile).cliFirstLaunchSentAt, null);
	assert.deepEqual(await run(() => ({ ok: true })), { ok: true, firstLaunch: true }, "the first accepted launch says first_launch");
	assert.equal(readTelemetryState(stateFile).cliFirstLaunchSentAt, "2026-12-01T00:00:00.000Z");
	assert.deepEqual(await run(() => ({ ok: true })), { ok: true, firstLaunch: false }, "the page still offers its first launch, the launcher no longer does");
	assert.equal(runtime.firstLaunch, true);
	resetCliLaunchForTests();
} finally {
	rmSync(dir, { recursive: true, force: true });
}
console.log("PASS cli:launched first_launch ends with its own receipt, not the page's acknowledgement");
