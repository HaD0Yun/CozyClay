#!/usr/bin/env node
// State changes delivered, not asked for (bin/agent/studio-events.mjs, event-delivery.mjs, src/live-control.js): the
// queue routes by session and workspace, coalesces by key, says what its bound drops; a wait ends on the event that ends
// it and tells the time it slept; a task run is told each change once; the editor forwards its bus events, holds them
// while no hub is there and says what it could not keep; a motion whose turn the user stopped is not installed unasked.
import assert from "node:assert/strict";
import { createStudioEvents } from "../../bin/agent/studio-events.mjs";
import { taskHearing, taskNote } from "../../bin/agent/event-delivery.mjs";
import { waitOutGesture } from "../../bin/agent/studio-busy-wait.mjs";
import { createJob, installIn } from "../../bin/agent/motion-job.mjs";
import { createLiveControl } from "../../src/live-control.js"; import { LIVE_EVENT_BUFFER } from "../../src/live-events.js";

{
	const events = createStudioEvents({ bound: 3 });
	const a = events.receive({ names: ["task.userEdit", "board"], workspaceId: "wa", sessionId: "s1" }), b = events.receive({ names: ["task.userEdit"], workspaceId: "wb" });
	events.publish({ name: "task.userEdit", payload: { taskId: "t", keys: ["object:a"] }, workspaceId: "wa" });
	events.publish({ name: "task.userEdit", payload: { taskId: "t", keys: ["object:b"] }, workspaceId: "wa" });
	events.publish({ name: "board", payload: { type: "task.done" }, sessionId: "s2" });
	events.publish({ name: "board", payload: { type: "task.done" }, sessionId: "s1" });
	const taken = a.take();
	assert.deepEqual(taken.events.map(e => [e.name, e.payload.keys ?? e.payload.type]), [["task.userEdit", ["object:a", "object:b"]], ["board", "task.done"]], "one workspace's and one session's, the unread edit merged");
	assert.equal(b.take().events.length, 0, "another window hears nothing of it");
	assert.deepEqual(a.take(), { events: [], dropped: {} }, "taken once");
	console.log("PASS the queue: routed by workspace and session, coalesced by key, each event taken once");
}
{
	const events = createStudioEvents({ bound: 3 }), r = events.receive({ names: ["board"], sessionId: "s" });
	for (let i = 0; i < 5; i++) events.publish({ name: "board", payload: { type: `e${i}` }, sessionId: "s" });
	const taken = r.take();
	assert.deepEqual([taken.events.map(e => e.payload.type), taken.dropped], [["e2", "e3", "e4"], { board: 2 }], "the bound keeps the newest and says how many went");
	assert.match(taskNote({ events: [], dropped: { "task.userEdit": 2 } }), /2 older task\.userEdit events were left out/);
	console.log("PASS the bound: the oldest go, counted by name, and the note says so");
}
{
	const events = createStudioEvents(), sleep = events.sleeper({ workspaceId: "w" });
	let busy = true;
	setTimeout(() => { busy = false; events.publish({ name: "gesture.ended", workspaceId: "w" }); }, 120);
	const started = Date.now();
	const waited = await waitOutGesture(async () => { if (busy) throw Object.assign(new Error("Finish the current editor gesture first."), { code: "TARGET_BUSY" }); return "landed"; }, { sleep });
	assert.equal(waited.result, "landed");
	assert.ok(Date.now() - started < 400, `the gesture's end ends the wait (${Date.now() - started} ms; the backoff alone: 750 ms)`);
	assert.ok(Math.abs(waited.waitedMs - (Date.now() - started)) < 60, "the time told is the time slept");
	assert.equal(sleep.waits.gesture.woken, 1);
	const plain = createStudioEvents().sleeper({ workspaceId: "w" }), t0 = Date.now();
	assert.equal(await plain(60, null, "notReady"), true, "a wait no event ends sleeps its time");
	assert.ok(Date.now() - t0 >= 55);
	console.log("PASS the waits: a gesture's end wakes the re-send and the waited time is what was slept; a wait with no event sleeps as before");
}
{
	const events = createStudioEvents(), hearing = taskHearing({ events, sessionId: "run", workspaceId: "w", taskId: "t1" });
	events.publish({ name: "task.dependencyChanged", payload: { taskId: "t1", key: "object:x", by: "t2" }, workspaceId: "w" });
	events.publish({ name: "task.userEdit", payload: { taskId: "t9", keys: ["object:z"] }, workspaceId: "w" });
	assert.equal(hearing.heard(), "Studio event observation (task.dependencyChanged):\n- object:x, which this task reads, was changed by task t2.");
	const notice = { code: "DEPENDENCY_CHANGED", message: "object:x, which this task reads, was changed by task t2." };
	const [tool] = hearing.tools([{ name: "run_action", handler: async () => ({ ok: true, warnings: [notice] }) }]);
	assert.deepEqual((await tool.handler({})).warnings, [], "the receipt's notice of what the note told is left out");
	events.publish({ name: "task.userEdit", payload: { taskId: "t1", keys: ["object:a"] }, workspaceId: "w" });
	const [refusing] = hearing.tools([{ name: "run_action", handler: async () => { throw Object.assign(new Error("object:a changed outside this task (the user, or an undo) since it last looked; read it again, then retry."), { code: "STALE_TARGET" }); } }]);
	await assert.rejects(refusing.handler({}), /STALE_TARGET|changed outside/);
	assert.equal(hearing.heard(), null, "a refusal that named the user's change already told it");
	assert.equal(hearing.close().notes, 1);
	console.log("PASS a task run: told each change once, at its next step or by its receipt, whichever comes first");
}
{
	const sent = [], sockets = [], target = new EventTarget();
	class Socket { constructor() { this.readyState = 0; this.OPEN = 1; sockets.push(this); } send(text) { sent.push(JSON.parse(text)); } close() { this.readyState = 3; } }
	const control = createLiveControl({ WebSocketImpl: Socket, workspaceId: "w", busEvents: target, listen: () => () => {}, timers: { setTimeout: () => 0, clearTimeout: () => {}, now: () => 0 } });
	const emit = detail => target.dispatchEvent(new CustomEvent("cozyclay:command", { detail }));
	for (let i = 0; i < LIVE_EVENT_BUFFER + 2; i++) emit({ type: "task.userEdit", taskId: `t${i}`, keys: ["object:a"], extra: "not sent" });
	emit({ type: "job.completed", jobId: "j" });
	const socket = sockets[0];
	socket.readyState = 1; socket.onopen(); await socket.onmessage({ data: JSON.stringify({ type: "workspace", handle: "w" }) });
	const events = sent.filter(frame => frame.type === "event");
	assert.equal(events.length, LIVE_EVENT_BUFFER + 1, "the held events, then what could not be kept");
	assert.deepEqual(events[0], { type: "event", name: "task.userEdit", payload: { taskId: "t2", keys: ["object:a"] } }, "only the forwarded fields");
	assert.deepEqual(events.at(-1), { type: "event", name: "events.dropped", payload: { count: 2, names: { "task.userEdit": 2 } } });
	emit({ type: "gesture.ended" });
	assert.deepEqual(sent.at(-1), { type: "event", name: "gesture.ended", payload: {} }, "sent at once once connected");
	control.close();
	console.log("PASS the editor: forwarded bus events with their fields, held while no hub is there, the overflow said");
}
{
	const seat = { hold: step => step(), mark: async () => {}, rollback: async () => {}, sceneOf: () => "s" };
	const job = createJob({ seat, scene: "s", row: null });
	job.stopped = true; job.leave();
	let installs = 0;
	await assert.rejects(installIn(job, async () => { installs++; }), error => error.code === "kept" && /stopped the turn/.test(error.message));
	job.stopped = false; job.adopt(seat);
	await installIn(job, async () => { installs++; });
	assert.equal(installs, 1, "asked for later (motion_result install: true), it goes in");
	console.log("PASS a stopped turn's motion: kept out and offered, not waiting for a turn; installed when asked");
}
