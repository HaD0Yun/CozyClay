#!/usr/bin/env node
// The editor's usage events on an npm install go page -> own server -> analytics host (bin/telemetry-relay.mjs).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer, request } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EVENT_PROPERTIES } from "../src/analytics.js";
import { createTelemetryRelay, RELAYED_EVENTS } from "../bin/telemetry-relay.mjs";
import { clientOf, cliUsage, countCall, failureOf, mcpUsage } from "../bin/agent-usage.mjs";
import { readTelemetryState, setTelemetryEnabled, takeRuntimeTelemetryConfig } from "../bin/telemetry-state.mjs";

for (const name of RELAYED_EVENTS) assert.ok(name === "$pageview" || Object.hasOwn(EVENT_PROPERTIES, name), "the page can send " + name);

const folder = mkdtempSync(join(tmpdir(), "cozyclay-relay-")), stateFile = join(folder, "state.json");
const sent = [];
let answer = true;
const env = {};
const telemetry = {
	stateFile, env, updateStatus: () => "latest",
	takeRuntime: () => takeRuntimeTelemetryConfig(stateFile, { appVersion: "4.0.0", officialPackage: true, installKind: "npx", launchHost: "none", env }),
	fetchImpl: async (url, { body }) => { sent.push({ url, ...JSON.parse(body) }); return { ok: answer }; },
};
const relay = createTelemetryRelay(telemetry);
const server = createServer((req, res) => { if (!relay(req, res, req.url)) res.writeHead(404).end(); });
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const host = "127.0.0.1:" + server.address().port, origin = "http://" + host;
const ask = (method, path, { body, headers = {} } = {}) => new Promise((resolve, reject) => {
	const req = request({ host: "127.0.0.1", port: server.address().port, method, path, headers: { host, ...headers } }, res => {
		let text = "";
		res.on("data", part => { text += part; });
		res.on("end", () => resolve({ status: res.statusCode, text }));
	});
	req.on("error", reject);
	req.end(body);
});
const post = (event, properties, headers = { origin }) => ask("POST", "/__cozyclay/e/", { headers, body: JSON.stringify({ event, properties }) });
const settle = () => new Promise(resolve => setTimeout(resolve, 30));
const take = async () => { await settle(); return sent.splice(0); };

try {
	const config = JSON.parse((await ask("GET", "/__cozyclay/analytics")).text);
	const { installationId } = readTelemetryState(stateFile);
	assert.equal(config.telemetryEnabled, true);
	assert.equal(config.firstLaunch, true);
	assert.ok(!JSON.stringify(config).includes(installationId) && !("apiKey" in config), "the page learns neither the id nor the key");

	const session = "01234567-89ab-7def-8123-456789abcdef";
	assert.equal((await post("studio:ready", { boot: "lt2s", distinct_id: "forged", app_version: "9", internal_qa: true, $ip: "1.2.3.4", $browser: "Chrome", $session_id: session,
		note: "a free text", path: "/Users/someone/secret.js", nested: { a: 1 } })).status, 204);
	const [ready] = await take();
	assert.equal(ready.distinct_id, installationId);
	assert.deepEqual(ready.properties, { boot: "lt2s", app_version: "4.0.0", internal_qa: false, distribution: "npm", origin_kind: "local", os: ready.properties.os, install_kind: "npx",
		launch_host: "none", update_status: "latest", $process_person_profile: false, $host: host, $pathname: "/scene/", $current_url: origin + "/scene/", $lib: "cozyclay-scene", $session_id: session, $browser: "Chrome" });

	for (const headers of [{}, { origin: "http://example.com" }, { origin, "sec-fetch-site": "cross-site" }]) assert.equal((await post("studio:ready", {}, headers)).status, 403);
	assert.equal((await ask("GET", "/__cozyclay/analytics", { headers: { "sec-fetch-site": "cross-site" } })).status, 403);
	assert.equal((await post("desktop:anything", {})).status, 400);
	assert.equal((await post("studio:ready", { boot: "x".repeat(9000) })).status, 400);
	assert.deepEqual(await take(), []);

	// The first launch is over once the analytics host took it, not before.
	answer = false;
	await post("install:first_launch", {});
	assert.equal((await take()).length, 1);
	assert.equal(readTelemetryState(stateFile).firstLaunchedAt, null);
	answer = true;
	await post("install:first_launch", {});
	await take();
	assert.ok(readTelemetryState(stateFile).firstLaunchedAt);

	// Agents' tools.
	assert.equal(clientOf("claude-code"), "claude_code");
	assert.equal(clientOf("codex-mcp-client"), "codex");
	assert.equal(clientOf("My Private Agent"), "other");
	assert.equal(clientOf(undefined), "unknown");
	for (const [message, reason] of [["Stale scene revision. Read the source again", "stale"], ["No edits applied. 1 not found", "no_match"], ["Preview rejected the update.", "rejected"],
		["Scene editor unavailable. Start the preview", "offline"], ["Step 2 (object.update): No such object", "refused"], ["Missing argument: revision", "invalid"], ["Something /Users/me/x.js", "other"]]) {
		assert.equal(failureOf(new Error(message)), reason, message);
	}
	assert.deepEqual(countCall({}, "scene_control", { result: { done: [{ changed: true }, { changed: false }] } }), { calls: 1, tool_control: 1, steps: 2, steps_unchanged: 1 });
	assert.deepEqual(countCall({}, "private-name", {}), { calls: 1, tool_other: 1 });

	const usage = mcpUsage(telemetry, { idleMs: 20 });
	usage.client("claude-code");
	await take();
	assert.deepEqual(sent, [], "a connected agent that calls nothing is not counted");
	for (let i = 0; i < 4; i++) usage.note("scene_edit", i === 3 ? { error: new Error("Stale scene revision. /Users/me") } : {});
	await new Promise(resolve => setTimeout(resolve, 60));
	const batches = await take();
	assert.equal(batches.reduce((sum, { properties }) => sum + properties.calls, 0), 4, "the events add up to every call");
	assert.equal(batches.length, 2);
	assert.ok(batches.every(({ event, properties, distinct_id }) => event === "agent:tools_used" && properties.client === "claude_code" && properties.surface === "mcp" && distinct_id === installationId));
	assert.equal(batches[1].properties.fail_stale, 1);
	assert.ok(!JSON.stringify(batches).includes("/Users/"));
	usage.note("scene_read", {});
	await usage.close();
	assert.equal((await take()).length, 1, "what is left goes out when the client leaves");

	let at = new Date(2026, 11, 28, 12).getTime();
	const command = outcome => { cliUsage(telemetry, "status", { now: () => at }).done(outcome); };
	command({});
	assert.equal((await take()).length, 1, "the day's first command");
	command({}); command({ error: new Error("Open the editor") });
	assert.deepEqual(await take(), []);
	at += 61_000;
	command({});
	const [gathered] = await take();
	assert.equal(gathered.properties.calls, 2);
	assert.equal(gathered.properties.fail_offline, 1);
	at += 24 * 3600_000;
	command({});
	assert.equal((await take()).reduce((sum, { properties }) => sum + properties.calls, 0), 2, "nothing is lost overnight");

	// Off is off, for a page that is already open too.
	setTelemetryEnabled(stateFile, false);
	assert.deepEqual(JSON.parse((await ask("GET", "/__cozyclay/analytics")).text), { distribution: "npm", telemetryEnabled: false });
	await post("studio:ready", { boot: "lt2s" });
	command({});
	const quiet = mcpUsage(telemetry);
	quiet.note("scene_read", {});
	await quiet.close();
	assert.deepEqual(await take(), []);
	setTelemetryEnabled(stateFile, true);
	env.DO_NOT_TRACK = "1";
	await post("studio:ready", { boot: "lt2s" });
	assert.deepEqual(await take(), []);
	delete env.DO_NOT_TRACK;
	env.GITHUB_ACTIONS = "true";
	await post("studio:ready", { boot: "lt2s" });
	assert.deepEqual(await take(), []);
	readFileSync(stateFile);
	console.log("PASS the editor's events and agents' tool counts pass only as listed, under the installation's id, and not at all when off");
} finally {
	server.close();
	rmSync(folder, { recursive: true, force: true });
}
