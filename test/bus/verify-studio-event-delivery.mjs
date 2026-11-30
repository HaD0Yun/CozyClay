#!/usr/bin/env node
// What a running loop reads of its events and when (bin/agent/event-delivery.mjs, motion-events.mjs, main-events.mjs,
// src/live-events.js): a motion that ended reaches its turn at the next step, once, and the review before the reply does
// not wait for it; the coordinator hears a task's end at a step unless that end leaves the finished scene to review; a
// task is told only of lost events that concern tasks; an event the socket did not take is held; a note is the editor's
// in the session's record and in the restored transcript.
import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fauxAssistantMessage, fauxText, fauxToolCall } from "@earendil-works/pi-ai/providers/faux";
import { createFakeModel } from "../fixtures/fake-model.mjs";
import { createAgentRunner } from "../../bin/agent/agent-runner.mjs";
import { createSessionStore, transcriptFromHistory } from "../../bin/agent/session-store.mjs";
import { createStudioEvents } from "../../bin/agent/studio-events.mjs";
import { taskHearing, turnHeard } from "../../bin/agent/event-delivery.mjs";
import { mainInbox } from "../../bin/agent/main-events.mjs";
import { motionEvents } from "../../bin/agent/motion-events.mjs";
import { createMotionDoor } from "../../bin/agent/motion-door.mjs";
import { forwardBusEvents } from "../../src/live-events.js";

const tick = (ms = 5) => new Promise(resolve => setTimeout(resolve, ms));
const DONE = { report: "She sits.\nMissing: none", missing: "none", frames: 24, characterIds: ["c1"], objectIds: [], switched: [], installed: true, undo: ["r1"] };
// a background motion whose writer ends when release() is called
const motion = sessionId => {
	const events = createStudioEvents(), gate = {};
	const run = async ({ onScene, exclusive }) => { onScene({ characters: { c1: "c1" }, props: {} }); await new Promise(resolve => { gate.release = resolve; }); return exclusive(async () => DONE); };
	const moves = motionEvents({ events, value: { sessionId, turnId: "t" } });
	return { events, gate, door: moves.attach(createMotionDoor({ run, mark: async () => ({}), rollback: async () => ({}), background: true, ended: moves.ended })) };
};

{
	const { events, gate, door } = motion("s-door");
	await door.handler({ request: "c1 sits" }, {});
	assert.deepEqual([door.pending(), door.pending(true), await door.heard()], [true, false, null], "while it is written: to collect, not ended, nothing heard");
	gate.release(); await tick();
	assert.deepEqual([door.pending(), door.pending(true)], [false, true], "ended and unread: the next step hands it over, so the review before the reply does not wait for it");
	const note = await door.heard();
	assert.equal(note, `Studio motion observation (event motion.ended): the motion started in this turn has ended. Its result, as motion_result answers it:\n${note.slice(note.indexOf("\n") + 1)}`);
	assert.equal(JSON.parse(note.slice(note.indexOf("\n") + 1)).installed, true);
	assert.deepEqual([await door.heard(), await door.unfinished(), door.pending()], [null, null, false], "told once: not at a later step, not at the turn's end");
	door.closed();
	assert.equal(events.stats().receivers, 0, "the turn's receiver is closed with its stream");
	console.log("PASS a motion that ended: handed over at the next step, once; the review does not wait for it");
}
{
	// the agent collects the result itself: no note
	const { gate, door } = motion("s-collected");
	await door.handler({ request: "c1 sits" }, {});
	setTimeout(() => gate.release(), 10);
	const answer = await door.with([]).find(tool => tool.name === "motion_result").handler({}, {});
	assert.equal(answer.installed ?? answer.draft, true);
	await tick(20);
	if (answer.draft) await door.with([]).find(tool => tool.name === "motion_result").handler({}, {});
	assert.deepEqual([door.pending(), await door.heard()], [false, null], "a result motion_result answered is not told again");
	console.log("PASS a motion the agent collected: no note");
}
{
	// on the real loop, with the session's record: the note is the editor's message, in the record and out of the transcript
	const dir = mkdtempSync(join(tmpdir(), "cozyclay-event-notes-")), store = createSessionStore(dir);
	const { gate, door } = motion("s-loop"), frames = [], fake = createFakeModel();
	const light = { name: "add_light", description: "adds a light", parameters: { type: "object", properties: {}, additionalProperties: false }, handler: async () => { gate.release(); await tick(20); return { ok: true, affectedIds: ["lamp"] }; } };
	const reads = [];
	fake.fauxProvider.setResponses([
		fauxAssistantMessage([fauxToolCall("motion", { request: "c1 sits" }, { id: "m1" })]),
		fauxAssistantMessage([fauxToolCall("add_light", {}, { id: "l1" })]),
		async context => { reads.push(context.messages.at(-1)); return fauxAssistantMessage([fauxText("She sits; the light is in.")]); },
	]);
	const runner = createAgentRunner({ models: fake.models, fauxProvider: fake.fauxProvider, sessionStore: store });
	const session = await runner.openSession("event-notes");
	for await (const frame of session.start({ text: "she sits, add a light", model: "faux/scripted", tools: door.with([light]), unfinished: door.unfinished, heard: turnHeard([door.heard], frame => frames.push(frame)) })) frames.push(frame);
	await runner.close();
	assert.equal(reads.length, 1, "three model calls: the result needed none of its own");
	assert.match(reads[0].content[0].text, /^Studio motion observation \(event motion\.ended\): /, "the third call reads the result as the editor's note");
	assert.equal(frames.filter(frame => frame.type === "tool.start").map(frame => frame.name).join(), "motion,add_light", "no motion_result call");
	const delivered = frames.filter(frame => frame.type === "event.delivered");
	assert.deepEqual(delivered.map(frame => frame.names), ["motion.ended"], "the panel's frame names the event");
	assert.equal(delivered[0].chars, reads[0].content[0].text.length);
	const record = readdirSync(dir).filter(name => name.endsWith(".jsonl")).map(name => readFileSync(join(dir, name), "utf8")).join("\n");
	assert.equal(record.split("Studio motion observation (event motion.ended)").length - 1, 1, "once in the session's record");
	const users = transcriptFromHistory(store.read("event-notes").history).filter(entry => entry.kind === "user").map(entry => entry.text);
	assert.deepEqual(users, ["she sits, add a light"], "only the user's own message is a user bubble");
	assert.deepEqual(transcriptFromHistory([{ role: "user", content: [{ type: "text", text: "Studio event observation (task.userEdit):\n- the user edited object:a in the Studio while this task ran; it is in this task's scope." }] }]).filter(entry => entry.kind === "user"), [], "nor is a task's or a coordinator's event note");
	console.log("PASS on the loop: the note costs no model call, is in the session's record once and is not shown as the user's message");
}
{
	// a note that cannot be made does not fail the turn
	const frames = [], warn = console.warn;
	console.warn = () => {};
	const heard = turnHeard([async () => { throw new Error("no note"); }, () => "Studio event observation (task.userEdit):\n- x", undefined], frame => frames.push(frame));
	const message = await heard();
	console.warn = warn;
	assert.deepEqual([message.content.length, frames], [1, [{ type: "event.delivered", names: "task.userEdit", chars: 45 }]]);
	assert.equal(turnHeard([undefined, null], () => {}), undefined, "a turn with nothing to hear gets no heard at all");
	console.log("PASS a turn's hearing: one source failing leaves the others' note");
}
{
	const tasks = [{ status: "done" }, { status: "running" }];
	const main = { sessionId: "m", host: { workspaceId: "w" }, changed: new Set(), board: { board: () => tasks } };
	const inbox = mainInbox({ main, terminal: new Set(["task.done", "task.failed"]), ended: new Set(["done", "failed"]) });
	inbox.tell({ type: "task.started", taskId: "a" });
	assert.equal(inbox.heard(null), null, "no end yet: the events wait for the next context");
	inbox.tell({ type: "task.done", taskId: "a" }); main.changed.add("object:x");
	assert.match(inbox.heard(null), /^Studio event observation \(task\.started, task\.done\):\n<task-events>\[\{"type":"task\.started"/, "an end while another task still runs is heard at the step");
	tasks[1].status = "done";
	inbox.tell({ type: "task.done", taskId: "b" });
	assert.deepEqual([inbox.heard(null), inbox.size], [null, 1], "the request's last end stays for the turn that reviews the finished scene");
	assert.match(inbox.heard(null, { reviewing: false }), /\(task\.done\)/, "a turn that is not reviewed hears it");
	inbox.tell({ type: "task.failed", taskId: "c" }); main.changed.clear();
	assert.match(inbox.heard(null), /\(task\.failed\)/, "with nothing left to review it is heard");
	inbox.close();
	console.log("PASS the coordinator: a task's end is heard at a step, except the one that leaves the finished scene to review");
}
{
	// the hub calls the sidecar's receiver inside its frame handler: an event that does not read as its kind fails nothing
	const events = createStudioEvents(), receiver = events.receive({ names: ["task.userEdit"], workspaceId: "w" });
	events.publish({ name: "task.userEdit", payload: { taskId: "t", keys: ["object:a"] }, workspaceId: "w" });
	assert.doesNotThrow(() => events.publish({ name: "task.userEdit", payload: { taskId: "t", keys: 5 }, workspaceId: "w" }));
	assert.deepEqual(receiver.take().events.map(event => event.payload.keys), [["object:a"]], "merged with what reads as keys");
	assert.equal(events.publish({ name: "board", payload: { type: "task.done" }, workspaceId: "w" }), 0, "a sidecar's event name from an editor is no event");
	console.log("PASS the queue: a malformed event fails nothing; each side publishes only its own events");
}
{
	const events = createStudioEvents(), hearing = taskHearing({ events, sessionId: "run", workspaceId: "w", taskId: "t1" });
	events.publish({ name: "events.dropped", payload: { count: 3, names: { "gesture.ended": 3 } }, workspaceId: "w" });
	assert.equal(hearing.heard(), null, "lost events that concern no task are not told to one");
	events.publish({ name: "events.dropped", payload: { count: 5, names: { "gesture.ended": 3, "task.userEdit": 2 } }, workspaceId: "w" });
	assert.equal(hearing.heard(), "Studio event observation (events.dropped):\n- the Studio could not send 2 of its events while it was not connected (task.userEdit 2).");
	hearing.close();
	console.log("PASS a task run: told of the lost events that concern tasks, with their count");
}
{
	// the writer's inbox of the motion door: a message is read between the writer's steps; once the writer has answered
	// (its report, or a compile that took the report) a waiting message is dropped, so the report stays the run's
	const events = createStudioEvents(), told = [];
	const steering = motionEvents({ events, value: { sessionId: "s-w", turnId: "t1" }, tell: (turnId, frame) => told.push(`${frame.type} ${frame.state} ${frame.id} ${turnId}`) }).steering();
	const queue = [], listeners = new Set();
	const agent = { steer: message => queue.push(message), subscribe: listener => { listeners.add(listener); return () => listeners.delete(listener); }, clearSteeringQueue: () => { queue.length = 0; } };
	const emit = event => { for (const listener of [...listeners]) listener(event); };
	const send = id => events.publish({ name: "steer", sessionId: "s-w", payload: { text: `message ${id}`, images: [], id, turnId: "t1" } });
	steering.inbox.attach(agent);
	assert.equal(send("a"), 1);
	assert.equal(queue[0].content[0].text, "USER'S WORDS (a message the user sent to the Studio while you work, exactly as typed):\nmessage a", "told whose words they are, as the writer's request tells it, then the words as typed");
	emit({ type: "message_end", message: queue.shift() });
	emit({ type: "message_end", message: { role: "assistant", content: [{ type: "toolCall", name: "motion" }] } });
	emit({ type: "tool_execution_end", result: { content: [] } });
	send("b");
	emit({ type: "message_end", message: { role: "assistant", content: [{ type: "text", text: "She sits.\nMissing: none" }] } });
	assert.deepEqual([told, queue.length], [["motion.steer received a t1", "motion.steer dropped b t1"], 0], "read while it works; dropped once it has answered, and out of the writer's queue");
	send("c");
	assert.equal(told.at(-1), "motion.steer dropped c t1", "a message after the answer is said dropped at once");
	steering.close();
	const again = motionEvents({ events, value: { sessionId: "s-w", turnId: "t2" }, tell: (turnId, frame) => told.push(`${frame.state} ${frame.id}`) }).steering();
	again.inbox.attach(agent);
	events.publish({ name: "steer", sessionId: "s-w", payload: { text: "message d", images: [], id: "d", turnId: "t2", of: "task" } });
	assert.equal(queue.at(-1).content[0].text, "COORDINATOR'S WORDS (added to this task's instructions while you work):\nmessage d", "a coordinator's steer of a task is told as the coordinator's");
	emit({ type: "tool_execution_end", result: { content: [], terminate: true } });
	assert.equal(told.at(-1), "dropped d", "a compile that took the report ends it too");
	again.close();
	assert.equal(events.publish({ name: "steer", payload: { text: "x" }, workspaceId: "w" }), 0, "an editor cannot publish a sidecar's event");
	assert.equal(send("e"), 0, "with no writer at work the message reaches none");
	console.log("PASS the writer's inbox: a message reaches the writer while it works and never replaces its report");
}
{
	const target = new EventTarget(), sent = [];
	let up = false;
	const forward = forwardBusEvents({ target, send: frame => { if (!up) return undefined; sent.push(`${frame.name} ${frame.payload.taskId ?? ""}`.trim()); return true; } });
	const emit = detail => target.dispatchEvent(new CustomEvent("cozyclay:command", { detail }));
	forward.open(); // the handshake is done, then the socket goes without a close seen yet
	emit({ type: "task.userEdit", taskId: "a", keys: [] });
	emit({ type: "gesture.ended" });
	up = true;
	emit({ type: "task.userEdit", taskId: "b", keys: [] });
	assert.deepEqual(sent, [], "an event the socket did not take is held, and one behind it waits its turn");
	forward.closed(); forward.open();
	assert.deepEqual(sent, ["task.userEdit a", "task.userEdit b"], "sent in order after the next handshake; a gesture's end is not held");
	emit({ type: "gesture.ended" });
	assert.equal(sent.at(-1), "gesture.ended", "sent at once while connected");
	forward.dispose();
	console.log("PASS the editor: an event the socket did not take is held, in order");
}
