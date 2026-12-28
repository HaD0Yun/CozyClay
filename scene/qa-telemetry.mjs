// What really leaves the editor in a browser: each thing once, under the installation's id, and nothing of the scene.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { runTool } from "../bin/scene/tools.mjs";
import { setTelemetryEnabled, takeRuntimeTelemetryConfig, readTelemetryState } from "../bin/telemetry-state.mjs";

const folder = mkdtempSync(join(tmpdir(), "cozyclay-secret-place-")), file = join(folder, "scene", "content.js"), stateFile = join(folder, "state.json");
mkdirSync(join(folder, "scene"));
// A light scene: the software renderer of the CI machine takes a minute over the example.
const example = readFileSync(new URL("../test/fixtures/editor-scene.mjs", import.meta.url), "utf8");
writeFileSync(file, example);
const sent = [], env = {};
const telemetry = { stateFile, env, fetchImpl: async (_url, { body }) => { sent.push(JSON.parse(body)); return { ok: true }; },
	takeRuntime: () => takeRuntimeTelemetryConfig(stateFile, { appVersion: "4.0.0", officialPackage: true, installKind: "npx", env }) };
const server = await serveScene({ port: 0, file, telemetry });
const port = server.address().port, url = `http://127.0.0.1:${port}/scene/`;
const b = await cameraBrowser();
const of = name => sent.filter(({ event }) => event === name).map(({ properties }) => properties);
async function until(name, count = 1) {
	for (let i = 0; i < 200 && of(name).length < count; i++) await new Promise(resolve => setTimeout(resolve, 50));
	assert.equal(of(name).length, count, name + " in " + JSON.stringify(sent.map(({ event }) => event)));
	return of(name).at(-1);
}
const ready = "window.__cozyclay?.editorCam && !!document.querySelector('.project-title')";
async function click(selector) {
	await b.waitFor(`!!document.querySelector(${JSON.stringify(selector)})`);
	await b.click(selector);
	await b.afterPaint();
}
const undoKey = async () => { for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key: "z", code: "KeyZ", modifiers: 2, windowsVirtualKeyCode: 90 }); };

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	// An automated page is not a visitor.
	await b.navigate(url);
	await b.waitFor(ready);
	await new Promise(resolve => setTimeout(resolve, 500));
	assert.deepEqual(sent, [], "a headless browser is not counted");

	const agent = (await b.evaluate("navigator.userAgent")).replace("HeadlessChrome", "Chrome");
	await b.send("Emulation.setUserAgentOverride", { userAgent: agent });
	await b.send("Page.addScriptToEvaluateOnNewDocument", { source: "Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false })" });
	await b.navigate(url);
	await b.waitFor(ready);
	assert.match((await until("studio:ready")).boot, /^(lt2s|2-5s|5-15s|gte15s)$/);
	for (const name of ["$pageview", "app:session_started", "install:first_launch"]) await until(name);
	assert.ok(readTelemetryState(stateFile).firstLaunchedAt);
	assert.deepEqual(of("craft:first_edit"), [], "opening a scene is no edit");

	// An agent's work in the editor is the agent's.
	const tool = steps => runTool({ file, port }, "scene_control", { steps });
	await tool([{ action: "object.add", args: { kind: "cube" } }]).catch(async () => tool([{ action: "shot.reset", args: {} }]));
	await assert.rejects(tool([{ action: "object.update", args: { id: "a private name", patch: { x: 1 } } }]));
	const refused = await until("studio:refused");
	assert.equal(refused.command, "object.update");
	assert.equal(refused.origin, "agent");
	assert.deepEqual(of("craft:first_edit"), [], "an agent's change is not the user's first edit");

	// The user's own.
	await click(".add-object-trigger");
	await click(".add-object-menu [role=menuitem]:not([aria-haspopup])");
	assert.equal((await until("craft:first_edit")).definition_version, 3);
	await undoKey();
	const undone = await until("edit:undone");
	assert.deepEqual([undone.via, undone.result], ["key", "done"]);

	// The scene file itself fails: said as that, not as a fault of the editor.
	writeFileSync(file, example + "\nthrow new TypeError('a private message');\n");
	const failed = await until("scene:source_failed");
	assert.deepEqual([failed.phase, failed.error_type], ["load", "TypeError"]);
	assert.deepEqual(of("app:error"), []);
	writeFileSync(file, example);

	// Leaving: how long and how much.
	await b.navigate("about:blank");
	const ended = await until("app:session_ended");
	for (const bucket of [ended.duration_bucket, ended.engaged_bucket]) assert.match(bucket, /^(lt1m|1-5m)$/);
	const friction = await until("app:friction_summary");
	assert.deepEqual([friction.undos, friction.refusals_agent, friction.edits !== "0"], ["1", "1", true]);

	const { installationId } = readTelemetryState(stateFile);
	assert.ok(sent.every(({ distinct_id }) => distinct_id === installationId));
	assert.equal(new Set(sent.map(({ properties }) => properties.$session_id)).size, 1);
	const everything = JSON.stringify(sent);
	for (const secret of ["private", "secret-place", "content.js", folder]) assert.ok(!everything.includes(secret), "nothing carries " + secret);

	// Off: the editor works and nothing leaves.
	setTelemetryEnabled(stateFile, false);
	sent.length = 0;
	await b.navigate(url);
	await b.waitFor(ready);
	await click(".add-object-trigger");
	await click(".add-object-menu [role=menuitem]:not([aria-haspopup])");
	await b.navigate("about:blank");
	await new Promise(resolve => setTimeout(resolve, 500));
	assert.deepEqual(sent, []);
	console.log("PASS the editor's usage events in a browser: each once, agents apart, no content, and none when off");
} finally {
	await b.close();
	server.closeAllConnections();
	server.close();
	rmSync(folder, { recursive: true, force: true });
}
