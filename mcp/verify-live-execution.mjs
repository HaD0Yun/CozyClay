#!/usr/bin/env node
/** Deterministic real-hub execution receipts; no timing-based absence assertions. */
import assert from "node:assert/strict";
import { once } from "node:events";
import { mock } from "node:test";
import { WebSocket } from "ws";
import { LiveHub, LiveMutationUncertainError, startLiveHub } from "./live-hub.mjs";
import { createToolHandlers } from "./tool-handlers.mjs";
import { MCP_TOOL_CATEGORIES } from "../src/analytics.js";
import { mcpToolCategory, mcpToolName } from "../src/execution-telemetry.js";

// Every tool the server observes (the live ones, read from the real registry)
// sends its own tool_name and a real category. A new tool without a mapping fails here.
// studio_run runs any editor command, read or write, so no closed category fits it.
const UNCATEGORIZED = ["studio_run"];
const observed = createToolHandlers({}).filter((tool) => tool.live).map((tool) => tool.name);
assert.ok(observed.length > 0 && UNCATEGORIZED.every((name) => observed.includes(name)));
for (const name of observed) {
	assert.equal(mcpToolName(name), name, `${name} has a tool_name`);
	assert.ok(MCP_TOOL_CATEGORIES.includes(mcpToolCategory(name)), name);
	assert.equal(mcpToolCategory(name) === "other", UNCATEGORIZED.includes(name), `${name} maps to a category`);
}

const bounded = (promise) => {
	let timer;
	return Promise.race([promise, new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("Fixture signal timed out")), 5_000); })]).finally(() => clearTimeout(timer));
};
const hub = await startLiveHub(0);
const telemetry = [];
const commandIds = [];
const originalSendEvent = hub.sendEvent.bind(hub);
const capture = (workspaceId, name, payload) => {
	if (name === "telemetry") telemetry.push(payload);
	return originalSendEvent(workspaceId, name, payload);
};
hub.sendEvent = capture;
const editor = { camera: { x: 0 }, characters: [{ id: "a", x: 0 }], objects: [] };
let mode = "ok";
let objectNumber = 0;
let withheld;
let ready;
let socket;
const receive = (raw) => {
	const frame = JSON.parse(raw.toString());
	if (frame.type === "workspace") { ready.resolve(frame.handle); return; }
	if (frame.type !== "cmd") return;
	commandIds.push(frame.id.replaceAll("-", ""));
	let value;
	let error;
	if (frame.name === "describe") {
		if (mode === "describe-failed") { error = "PRIVATE editor verification refused"; mode = "ok"; }
		else value = structuredClone(editor);
	} else if (frame.name === "set_camera") {
		if (mode === "timeout") { withheld.resolve(); return; }
		if (mode === "reject") error = "PRIVATE failure";
		else {
			editor.camera.x = frame.args.x ?? editor.camera.x;
			value = { camera: editor.camera };
			if (mode === "verification-failed") mode = "describe-failed";
		}
	} else if (frame.name === "update_character") {
		editor.characters[0].x = frame.args.x ?? editor.characters[0].x;
		value = { id: "a" };
	} else if (frame.name === "apply_batch") {
		const failed = mode === "rollback" || mode === "partial";
		if (mode !== "rollback" && mode !== "noop") editor.objects.push({ id: `object-${++objectNumber}` });
		value = { applied: [1], failed: failed ? [{ index: 2, error: "PRIVATE failure" }] : [], rolledBack: mode === "rollback" };
		} else throw new Error(`Unexpected command ${frame.name}`);
	socket.send(JSON.stringify(error ? { type: "result", id: frame.id, ok: false, error } : { type: "result", id: frame.id, ok: true, value }));
};
const connect = async () => {
	ready = Promise.withResolvers();
	socket = new WebSocket(`ws://127.0.0.1:${hub.server.address().port}/live`);
	socket.on("message", receive);
	await bounded(once(socket, "open"));
	socket.send(JSON.stringify({ type: "hello", role: "editor", version: 1, workspaceId: "private-editor" }));
	return bounded(ready.promise);
};
const disconnect = async (handle) => {
	const closed = bounded(Promise.all([once(socket, "close"), once(hub.editors.get(handle), "close")]));
	socket.close();
	await closed;
};
let handle = await connect();
let toolName;
const run = (name, command, args = {}) => (toolName = name, hub.runExclusive(name, handle, (resolved) => hub.observeExecution(name, resolved, async () => {
	try {
		await hub.command(command, args, resolved);
		await hub.command("describe", {}, resolved);
		return { content: [] };
	} catch { return { isError: true, content: [{ type: "text", text: "unchanged handler error prose" }] }; }
})));
const expect = (offset, outcome, applied) => {
	const events = telemetry.slice(offset);
	assert.deepEqual(events.map(({ event }) => event), ["mcp:tool_requested", "mcp:tool_executed", ...(applied ? ["mcp:result_applied"] : [])]);
	assert.equal(events[1].props.outcome, outcome);
	assert.match(events[0].props.request_id, /^[a-f0-9]{32}$/);
	assert.ok(events.every(({ props }) => props.request_id === events[0].props.request_id));
	assert.deepEqual(Object.keys(events[0].props).sort(), ["request_id", "tool_category", "tool_name"]);
	assert.deepEqual(Object.keys(events[1].props).sort(), ["duration_bucket", "outcome", "request_id", "tool_category", "tool_name"]);
	assert.ok(events.slice(0, 2).every(({ props }) => props.tool_name === toolName), `tool_name is ${toolName}`);
	if (applied) assert.deepEqual(Object.keys(events[2].props), ["request_id"]);
	assert.doesNotMatch(JSON.stringify(events), /PRIVATE|private-editor|unchanged handler/);
};
try {
	let offset = telemetry.length;
	await run("set_camera", "set_camera", { x: 2 });
	expect(offset, "succeeded", true);
	offset = telemetry.length;
	await run("set_camera", "set_camera", { x: 2 });
	expect(offset, "succeeded", false);
	offset = telemetry.length;
	await run("place_character", "update_character", { x: 3 });
	expect(offset, "succeeded", true);
	offset = telemetry.length;
	await run("describe_scene", "describe");
	expect(offset, "succeeded", false);
	assert.deepEqual([telemetry[offset].props.tool_category, telemetry[offset + 1].props.tool_name], ["read", "describe_scene"]);
	offset = telemetry.length;
	await run("private_unlisted_tool", "describe");
	toolName = "other"; expect(offset, "succeeded", false);
	assert.doesNotMatch(JSON.stringify(telemetry.slice(offset)), /private_unlisted_tool/);
	for (const [nextMode, outcome, applied] of [["noop", "succeeded", false], ["rollback", "failed", false], ["partial", "failed", true], ["ok", "succeeded", true]]) {
		mode = nextMode; offset = telemetry.length;
		await run("apply_batch", "apply_batch");
		expect(offset, outcome, applied);
	}
	mode = "reject"; offset = telemetry.length;
	await run("set_camera", "set_camera", { x: 4 });
	expect(offset, "failed", false);
	mode = "ok"; offset = telemetry.length;
	await run("set_camera", "set_camera", { x: 4 });
	expect(offset, "succeeded", true); // Retry is a new attempt, not a replay.
	mode = "verification-failed"; offset = telemetry.length;
	const unverified = await run("set_camera", "set_camera", { x: 5 });
	assert.equal(unverified.isError, true);
	expect(offset, "uncertain", false);
	mode = "describe-failed"; offset = telemetry.length;
	await run("set_camera", "set_camera", { x: 6 });
	assert.equal(editor.camera.x, 6, "failed observational baseline cannot block the mutation");
	expect(offset, "succeeded", false); // No evidence means no application claim.

	// Advance the real command timeout callback only after the editor has
	// received that exact mutation. The socket stays connected to observe it.
	mode = "timeout"; withheld = Promise.withResolvers(); offset = telemetry.length;
	mock.timers.enable({ apis: ["setTimeout"] });
	try {
		const timeout = run("set_camera", "set_camera", { x: 7 });
		await withheld.promise;
		mock.timers.tick(LiveHub.commandTimeoutMs("set_camera"));
		await timeout;
	} finally { mock.timers.reset(); }
	expect(offset, "uncertain", false);
	mode = "ok"; offset = telemetry.length;
	await assert.rejects(hub.observeExecution("set_camera", handle, () => { throw new LiveMutationUncertainError("PRIVATE uncertain"); }), LiveMutationUncertainError);
	expect(offset, "uncertain", false);
	offset = telemetry.length;
	await assert.rejects(hub.observeExecution("set_camera", handle, () => { throw new DOMException("PRIVATE aborted", "AbortError"); }), { name: "AbortError" });
	expect(offset, "cancelled", false);

	// Randomness, initial/terminal clock reads, and sync/async sinks cannot
	// change the operation's return value or turn it into a rejection.
	const sentinel = {};
	for (const options of [{ randomId() { throw new Error("random offline"); } }, { now() { throw new Error("clock offline"); } }]) {
		offset = telemetry.length;
		assert.equal(await hub.observeExecution("set_camera", handle, () => sentinel, options), sentinel);
		assert.equal(telemetry.length, offset);
	}
	let clockReads = 0;
	offset = telemetry.length;
	assert.equal(await hub.observeExecution("set_camera", handle, () => sentinel, { now() { if (clockReads++) throw new Error("terminal clock offline"); return 0; } }), sentinel);
	// The request leaves when the call starts (since 3.3.7), so a call whose terminal cannot be read still leaves it.
	assert.deepEqual(telemetry.slice(offset).map(({ event }) => event), ["mcp:tool_requested"], "a call without a terminal leaves its request");
	for (const sink of [() => { throw new Error("sink offline"); }, () => Promise.reject(new Error("sink offline"))]) {
		hub.sendEvent = sink;
		assert.equal(await hub.observeExecution("set_camera", handle, () => sentinel), sentinel);
	}
	hub.sendEvent = capture;

	// Pairing: a call reports its request when it starts and its terminal when
	// it ends, both to the one socket it started on. Each socket's own frames are read.
	const framesOf = (ws) => { const seen = []; ws.on("message", (raw) => { const frame = JSON.parse(raw.toString()); if (frame.name === "telemetry") seen.push(frame.payload); }); return seen; };
	const secondTab = new WebSocket(`ws://127.0.0.1:${hub.server.address().port}/live`);
	const secondReady = Promise.withResolvers();
	secondTab.on("message", (raw) => { const frame = JSON.parse(raw.toString()); if (frame.type === "workspace") secondReady.resolve(frame.handle); });
	await bounded(once(secondTab, "open"));
	secondTab.send(JSON.stringify({ type: "hello", role: "editor", version: 1, workspaceId: "private-second-tab" }));
	const secondHandle = await bounded(secondReady.promise);
	const secondFrames = framesOf(secondTab);
	let firstFrames = framesOf(socket);
	// While the call runs, its tab's socket is replaced by a reconnect under
	// the same workspace id. The new socket gets no part of that lifecycle.
	const gate = Promise.withResolvers(), started = Promise.withResolvers();
	offset = telemetry.length;
	const replaced = hub.observeExecution("describe_scene", handle, async () => { started.resolve(); await gate.promise; return { content: [] }; });
	await started.promise;
	await disconnect(handle);
	const oldFrames = firstFrames;
	handle = await connect();
	firstFrames = framesOf(socket);
	gate.resolve();
	await replaced;
	// Its request went to the socket it started on when it started; its terminal goes nowhere.
	assert.deepEqual(telemetry.slice(offset).map(({ event }) => event), ["mcp:tool_requested"], "a call whose socket was replaced reports only its request");
	assert.deepEqual([oldFrames, firstFrames, secondFrames].map((seen) => seen.map(({ event }) => event)), [["mcp:tool_requested"], [], []]);
	// One call on each of two connected tabs: each tab gets both frames of its
	// own call, in order, and no frame of the other tab's call or of the
	// replaced call above.
	await hub.observeExecution("describe_scene", handle, async () => ({ content: [] }));
	await hub.observeExecution("describe_scene", secondHandle, async () => ({ content: [] }));
	await bounded(new Promise((resolve) => { const poll = () => (firstFrames.length >= 2 && secondFrames.length >= 2 ? resolve() : setImmediate(poll)); poll(); }));
	for (const seen of [firstFrames, secondFrames]) {
		assert.deepEqual(seen.map(({ event }) => event), ["mcp:tool_requested", "mcp:tool_executed"]);
		assert.equal(seen[0].props.request_id, seen[1].props.request_id);
	}
	assert.notEqual(firstFrames[0].props.request_id, secondFrames[0].props.request_id, "each tab hears only its own call");
	const tabClosed = bounded(Promise.all([once(secondTab, "close"), once(hub.editors.get(secondHandle), "close")]));
	secondTab.close();
	await tabClosed;

	const ids = telemetry.filter(({ event }) => event === "mcp:tool_requested").map(({ props }) => props.request_id);
	assert.equal(new Set(ids).size, ids.length);
	assert.ok(ids.every((id) => !commandIds.includes(id)), "request IDs are not command IDs");
	await disconnect(handle);
	offset = telemetry.length;
	assert.equal(await hub.observeExecution("set_camera", handle, () => sentinel), sentinel);
	assert.equal(telemetry.length, offset, "detached editor is unobserved");
	handle = await connect();
	await hub.command("describe", {}, handle);
	assert.equal(telemetry.length, offset, "reconnect and non-MCP hub commands do not replay telemetry");
	console.log("MCP execution receipts PASS: real hub acknowledgements, aliases, no-op, rollback, partial failure, retry, verification/timeout uncertainty, cancellation, duplicate receipt, clock/random/sink failures, request/terminal pairing on one socket (replaced socket, two tabs), the live tool list's names and categories, disconnection and no replay");
} finally {
	// A failed assertion can leave a socket open; never hang on it.
	for (const client of hub.server.clients) client.terminate();
	await new Promise((resolve) => hub.server.close(resolve));
}
