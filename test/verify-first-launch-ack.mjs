// #1408: the first launch is marked only after the page confirms install:first_launch went out.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createStudioRoutes } from "../bin/studio-routes.mjs";
import { readTelemetryState } from "../bin/telemetry-state.mjs";
import { ackFirstLaunch } from "../src/first-launch-ack.js";

const dir = mkdtempSync(join(tmpdir(), "cc-first-launch-")), stateFile = join(dir, "state.json"), port = 5299;
const routes = createStudioRoutes({ port, stateFile, takeRuntime: () => ({}), update: { currentVersion: "0.0.0", stateDir: dir, kind: "npx", enabled: false, pkgRoot: dir } });
const call = (method, origin) => {
	const res = { status: 0, writeHead(s) { this.status = s; }, end() {} };
	const handled = routes({ method, headers: origin ? { origin } : {} }, res, new URL(`http://127.0.0.1:${port}/__cozyclay/first-launch`));
	return { handled, status: res.status };
};
try {
	assert.equal(readTelemetryState(stateFile).firstLaunchedAt, null);
	assert.deepEqual(call("POST", "https://evil.example"), { handled: true, status: 403 });
	assert.deepEqual(call("GET", `http://127.0.0.1:${port}`), { handled: true, status: 403 });
	assert.equal(readTelemetryState(stateFile).firstLaunchedAt, null, "a refused request marks nothing");
	assert.deepEqual(call("POST", `http://127.0.0.1:${port}`), { handled: true, status: 204 });
	assert.match(readTelemetryState(stateFile).firstLaunchedAt, /^\d{4}-/);

	const seen = [];
	assert.equal(await ackFirstLaunch("https://r.cozyclay.org", async (url, init) => { seen.push([url, init.method ?? "GET"]); return { ok: true }; }), true);
	assert.deepEqual(seen, [["https://r.cozyclay.org/", "GET"], ["/__cozyclay/first-launch", "POST"]]);
	const blocked = [];
	assert.equal(await ackFirstLaunch("https://r.cozyclay.org", async (url) => { blocked.push(url); throw new TypeError("Failed to fetch"); }), false);
	assert.deepEqual(blocked, ["https://r.cozyclay.org/"], "a blocked analytics host never acknowledges");
	console.log("PASS first launch is marked only after the page confirms install:first_launch went out");
} finally {
	rmSync(dir, { recursive: true, force: true });
}
