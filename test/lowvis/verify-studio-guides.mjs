#!/usr/bin/env node
// Guides read on demand and the hooks on what a call answered (bin/agent/studio-guides.mjs, agent-view.mjs) under the
// lowvis engine: a guide reaches a conversation with the first answer of its family, with an actions read of one of its
// actions, or by its own id; a script's call hands it on with the script's own answer, a refusal with the next answer;
// the view the model gets is the record of what the conversation holds (guidesInView); the coordinator and the old
// engine get none. frame_shot's size against the size asked is told (SHOT_SIZE). The coordinator's reply carries a done
// task's Missing line once (main-agent.mjs); a task's message gets no reply-language reminder; an old result keeps its guide.
import assert from "node:assert/strict";
import { turnAgentView, sizeTold } from "../../bin/agent/agent-view.mjs";
import { GUIDES, guidesInView, guidesOfCall } from "../../bin/agent/studio-guides.mjs";
import { createScriptTool } from "../../bin/agent/script-tool.mjs";
import { resultText } from "../../bin/agent/pi-tools.mjs";
import { doneClaimCorrection } from "../../bin/agent/main-agent.mjs";
import { budgetStudioRequest } from "../../bin/agent/studio-context-budget.mjs";

let session = 0;
function setup({ env = {}, main = false, answer = {} } = {}) {
	const editor = [];
	const value = { sessionId: `s${++session}`, context: { actionIndex: [], entities: [] }, ...(main ? { main: {} } : {}) };
	const handler = name => async args => { editor.push([name, args]); if (answer[name] instanceof Error) throw answer[name]; return answer[name] ?? (name === "inspect_studio" ? { actions: (args.ids ?? []).map(id => ({ id })) } : { ok: true, receiptId: "r" }); };
	const raw = ["run_action", "frame_shot", "inspect_studio", "verify_result", "arrange_objects", "patch_elements"].map(name => ({ name, handler: handler(name) }));
	const view = turnAgentView({ env, value, current: { actionIndex: [] }, invoke: async () => ({}) });
	return { editor, value, raw, tools: Object.fromEntries(view.tools(raw).map(tool => [tool.name, tool])), again: () => Object.fromEntries(turnAgentView({ env, value, current: { actionIndex: [] }, invoke: async () => ({}) }).tools(raw).map(tool => [tool.name, tool])) };
}
let n = 0;
const top = () => ({ toolCallId: `call-${++n}` });
const sculpt = { action: "object.sculpt", args: { id: "o1", recipe: [] } };

// the families: by tool, action and the fields its args name
assert.deepEqual(guidesOfCall("run_action", sculpt), ["build"]);
assert.deepEqual(guidesOfCall("run_action", { action: "object.duplicate", args: {} }), ["build"]);
assert.deepEqual(guidesOfCall("frame_shot", {}), ["camera"]);
assert.deepEqual(guidesOfCall("run_action", { action: "shot.setCameraRail", args: {} }), ["camera"]);
assert.deepEqual(guidesOfCall("run_action", { action: "stage.applyLighting", args: { preset: "dusk" } }), ["light"]);
assert.deepEqual(guidesOfCall("run_action", { action: "stage.setFilmback", args: {} }), []);
assert.deepEqual(guidesOfCall("run_action", { action: "object.set", args: { ops: [{ id: "o", set: { glow: { intensity: 2 } } }] } }), ["light"]);
assert.deepEqual(guidesOfCall("arrange_objects", { ops: [{ create: { kind: "spot-light" } }] }), ["light"]);
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "object", id: "o" }, set: { effect: { preset: "smoke" } } }] }), ["light"]);
assert.deepEqual(guidesOfCall("verify_result", { checks: ["lighting"] }), ["light"]);
assert.deepEqual(guidesOfCall("verify_result", { checks: ["framing"] }), []);
assert.deepEqual(guidesOfCall("arrange_objects", { ops: [{ create: { kind: "cube" } }] }), []);
assert.deepEqual(guidesOfCall("inspect_studio", { scope: "actions", ids: ["object.sculpt", "object.duplicate", "shot.create"] }), ["build", "camera"]);
assert.deepEqual(guidesOfCall("inspect_studio", { scope: "document", ids: ["object.sculpt"] }), []);
// a patch by the kind it targets: the stage's light fields, a shot's camera
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "stage" }, set: { "lighting.exposure": 1.1 } }] }), ["light"]);
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "stage" }, set: { "keyLight.intensity": 2 } }] }), ["light"]);
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "stage" }, set: { sensorId: "s35" } }] }), []);
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "shot", id: "s" }, set: { subjectIds: ["a"] } }, { target: { kind: "object", id: "o" }, set: { glow: {} } }] }), ["camera", "light"]);
assert.deepEqual(guidesOfCall("patch_elements", { ops: [{ target: { kind: "object", id: "o" }, set: { color: "#fff" } }] }), []);
console.log("PASS a call belongs to the guide of its tool, action, the kind it patches or the light fields it names");

// once per conversation, with the first answer of the family, the model's own call
{
	const { tools, again, editor } = setup();
	const first = await tools.run_action.handler(sculpt, top());
	assert.deepEqual(first.guide, { build: GUIDES.build });
	assert.equal(first.receiptId, "r", "the answer is the editor's, with the guide beside it");
	assert.equal((await tools.run_action.handler(sculpt, top())).guide, undefined, "not twice in a turn");
	assert.equal((await again().run_action.handler(sculpt, top())).guide, undefined, "not twice in a conversation");
	assert.deepEqual((await again().frame_shot.handler({ subjectIds: ["a"] }, top())).guide, { camera: GUIDES.camera });
	assert.equal((await tools.arrange_objects.handler({ ops: [{ create: { kind: "cube" } }] }, top())).guide, undefined, "a call of no family carries none");
	assert.equal(editor.length, 5, "every call reached the editor once");
}
// an actions read of a family's action hands it over with the declaration; a read by its own id answers it whenever asked
{
	const { tools, editor } = setup();
	const read = await tools.inspect_studio.handler({ scope: "actions", ids: ["object.sculpt", "object.duplicate"] }, top());
	assert.deepEqual(read.actions.map(row => row.id), ["object.sculpt", "object.duplicate"]);
	assert.deepEqual(read.guide, { build: GUIDES.build });
	const own = await tools.inspect_studio.handler({ scope: "actions", ids: ["guide.camera", "guide.build"] }, top());
	assert.deepEqual(own.guide, { camera: GUIDES.camera, build: GUIDES.build }, "an explicit read answers a guide the conversation has");
	assert.deepEqual(own.actions, [], "no action asked: the editor is not called");
	assert.equal(editor.length, 1);
	const mixed = await tools.inspect_studio.handler({ scope: "actions", ids: ["shot.create", "guide.nothing"] }, top());
	assert.deepEqual(editor.at(-1), ["inspect_studio", { scope: "actions", ids: ["shot.create"] }], "the editor reads the other ids");
	assert.equal(mixed.guide, undefined, "camera was read already");
	assert.equal(mixed.guideUnknown, "No guide nothing; the guides are guide.build, guide.light, guide.camera.");
}
// a refused call leaves its guide for the next answer the model reads
{
	const { tools } = setup({ answer: { run_action: Object.assign(new Error("refused"), { code: "INVALID_ARGUMENT" }) } });
	await assert.rejects(tools.run_action.handler({ action: "stage.applyLighting", args: {} }, top()), /refused/);
	const next = await tools.verify_result.handler({ checks: ["framing"] }, top());
	assert.deepEqual(next.guide, { light: GUIDES.light }, "it arrives with the next answer");
}
// a call inside a script carries its guide, and the script hands it on with its own answer: the code reads none of it
{
	const { tools } = setup();
	const script = createScriptTool({ tools: [tools.frame_shot, tools.inspect_studio, tools.run_action] });
	const first = await script.handler({ code: "const framed = await tools.frame_shot({ subjectIds: [\"a\"] }); return Object.keys(framed);" }, { toolCallId: "script-1" });
	assert.deepEqual(first.guide, { camera: GUIDES.camera }, "the first framing was inside the script: its answer has the guide");
	assert.deepEqual(first.value, ["ok", "receiptId"], "the script's code reads the editor's answer only");
	assert.equal(JSON.stringify(first.calls).includes("guide"), false, "no row repeats it");
	const read = await script.handler({ code: "return await tools.inspect_studio({ scope: \"actions\", ids: [\"guide.light\", \"guide.camera\"] });" }, { toolCallId: "script-2" });
	assert.deepEqual(read.guide, { light: GUIDES.light, camera: GUIDES.camera }, "a read by id inside a script is answered with that script, also for a guide the conversation has");
	assert.deepEqual(read.value, { actions: [] });
	const plain = await script.handler({ code: "await tools.run_action({ action: \"stage.applyLighting\", args: { preset: \"dusk\" } }); return 1;" }, { toolCallId: "script-3" });
	assert.equal("guide" in plain, false, "a script whose calls bring no guide answers as before");
	assert.equal((await tools.run_action.handler({ action: "stage.applyLighting", args: { preset: "night" } }, top())).guide, undefined, "a guide read by id is not handed over again");
	// a failed script still answers the guide its calls brought
	const other = setup({ answer: { run_action: Object.assign(new Error("refused"), { code: "INVALID_ARGUMENT" }) } });
	const failing = createScriptTool({ tools: [other.tools.frame_shot, other.tools.run_action] });
	const failed = await failing.handler({ code: "await tools.frame_shot({ subjectIds: [\"a\"] }); await tools.run_action({ action: \"object.sculpt\", args: {} });" }, { toolCallId: "script-4" });
	assert.equal(failed.ok, false);
	assert.deepEqual(failed.guide, { camera: GUIDES.camera }, "the refused sculpt's build guide waits");
	assert.deepEqual((await other.tools.verify_result.handler({ checks: ["framing"] }, top())).guide, { build: GUIDES.build });
}
// the view the model gets is the record: a guide whose answer never reached it, or that left the view, comes again
{
	const { tools, value } = setup();
	const result = (id, details) => ({ role: "toolResult", toolCallId: id, toolName: "run_action", isError: false, content: [{ type: "text", text: resultText(details) }] });
	const first = await tools.run_action.handler(sculpt, top());
	assert.ok(first.guide.build);
	// the answer was thrown away by a wrapper outside (the motion door refuses a call that changed what a motion holds): the view has no guide
	guidesInView(value.sessionId, [{ role: "user", content: [{ type: "text", text: "make it" }] }]);
	const second = await tools.run_action.handler(sculpt, top());
	assert.deepEqual(second.guide, { build: GUIDES.build }, "handed over again");
	guidesInView(value.sessionId, [result("c1", second)]);
	assert.equal((await tools.run_action.handler(sculpt, top())).guide, undefined, "the view holds it: not again");
	// the budget's short form of an old result keeps the guide whole, so the view still holds it
	const short = budgetStudioRequest({ systemPrompt: "", messages: [{ role: "user", content: [{ type: "text", text: "<studio-context>\n{}\n</studio-context>" }, { type: "text", text: "go" }] },
		...Array.from({ length: 44 }, (_, i) => [{ role: "assistant", content: [{ type: "toolCall", id: `c${i}`, name: "run_action", arguments: {} }] }, result(`c${i}`, { ok: true, pad: "x".repeat(12000), ...(i === 0 ? second : {}) })]).flat()] }).messages;
	assert.match(short.find(message => message.role === "toolResult").content[0].text, /more characters left out of this request/);
	guidesInView(value.sessionId, short);
	assert.equal((await tools.run_action.handler(sculpt, top())).guide, undefined, "a shortened result still counts");
	// a sidecar that restarted has an empty desk: the stored conversation says what it holds
	const restarted = setup();
	guidesInView(restarted.value.sessionId, [result("c1", second)]);
	assert.equal((await restarted.tools.run_action.handler(sculpt, top())).guide, undefined, "not handed over twice after a restart");
	assert.ok((await restarted.tools.frame_shot.handler({ subjectIds: ["a"] }, top())).guide.camera, "another family's guide still comes");
	// a conversation without a desk is left alone
	assert.equal(guidesInView("no-such-session", [result("c1", second)]), undefined);
}
// the coordinator's turns and the old engine hand none over
{
	const { tools } = setup({ main: true });
	assert.equal((await tools.run_action.handler(sculpt, top())).guide, undefined);
	assert.equal((await tools.inspect_studio.handler({ scope: "actions", ids: ["guide.build"] }, top())).guide, undefined);
	const old = setup({ env: { COZYCLAY_MOTION_ENGINE: "old" } });
	assert.equal(old.tools.run_action, old.raw[0], "old engine: the tool itself");
	assert.equal((await old.tools.run_action.handler(sculpt, top())).guide, undefined);
}
// through the runner (agent-runner.mjs studioView reads each request's view): an answer a wrapper outside throws away after
// the call ran takes its guide with it, and the next call of the family hands the guide over again, once
{
	const { createAgentRunner } = await import("../../bin/agent/agent-runner.mjs");
	const { createFakeModel } = await import("../fixtures/fake-model.mjs");
	const { tools, value } = setup();
	let calls = 0;
	const guarded = { name: "run_action", parameters: { type: "object", properties: { action: { type: "string" }, args: { type: "object" } }, additionalProperties: false },
		handler: async (args, call) => { const result = await tools.run_action.handler(args, call); if (++calls === 1) throw Object.assign(new Error("undone"), { code: "MOTION_RUNNING" }); return result; } };
	const fake = createFakeModel();
	fake.script([...[1, 2, 3].map(i => [{ type: "toolCall", id: `sculpt-${i}`, name: "run_action", arguments: sculpt }]), [{ type: "text", text: "done" }]]);
	const runner = createAgentRunner({ models: fake.models, fauxProvider: fake.fauxProvider, sessionStore: { read: () => null, append: async () => {} } });
	const session = await runner.openSession(value.sessionId, { surface: "studio" });
	for await (const frame of session.start({ surface: "studio", model: "faux/scripted", text: "make it", contextText: "<studio-context>\n{}\n</studio-context>", tools: [guarded] })) void frame;
	await runner.close();
	const lastResult = request => request.messages.filter(message => message.role === "toolResult").at(-1).content.map(part => part.text ?? "").join("");
	assert.equal(fake.calls.length, 4);
	assert.match(lastResult(fake.calls[1]), /MOTION_RUNNING/, "the first sculpt's answer was thrown away");
	assert.ok(lastResult(fake.calls[2]).includes(`"guide":{"build":${JSON.stringify(GUIDES.build)}}`), "the second sculpt's answer has the guide the model never read");
	assert.equal(lastResult(fake.calls[3]).includes("\"guide\""), false, "the third has none: the view holds it");
}
console.log("PASS a guide comes with its family's first answer, an actions read, or its own id; with the script's answer for a call inside it, late after a refusal; again when the view lost it");

// SHOT_SIZE: what frame_shot got against what it asked
{
	const intent = size => ({ subjectIds: ["a"], framing: { intent: { size, level: "eye", view: "front", side: "left" } } });
	const got = (size, warnings) => ({ ok: true, checks: { derivedSize: size, screenFraction: 0.4 }, ...(warnings ? { warnings } : {}) });
	assert.deepEqual(sizeTold("frame_shot", intent("medium shot"), got("wide shot")).warnings, [{ code: "SHOT_SIZE", message: "Framed as wide shot, asked medium shot (checks.derivedSize)." }]);
	assert.deepEqual(sizeTold("run_action", { action: "shot.frame", args: intent("close-up") }, got("medium close-up", [{ code: "OCCLUDED" }])).warnings.map(row => row.code), ["OCCLUDED", "SHOT_SIZE"]);
	// the size asked is read as the editor reads it: a crew's word for the same size is no difference
	assert.deepEqual(sizeTold("run_action", { action: "shot.frame", args: intent("MCU") }, got("wide shot")).warnings, [{ code: "SHOT_SIZE", message: "Framed as wide shot, asked medium close-up (checks.derivedSize)." }]);
	for (const [name, args, result] of [["frame_shot", intent("wide shot"), got("wide shot")], ["frame_shot", intent("close-up"), got("wide shot", [{ code: "TRAVEL_SIZE" }])],
		["frame_shot", intent("medium"), got("medium shot")], ["run_action", { action: "shot.frame", args: intent("Close Up") }, got("close-up")], ["frame_shot", null, got("wide shot")],
		["frame_shot", { subjectIds: ["a"], framing: { exact: {} } }, got("wide shot")], ["run_action", { action: "shot.create", args: intent("close-up") }, got("wide shot")], ["frame_shot", intent("close-up"), { ok: true }]]) {
		const out = sizeTold(name, args, result);
		assert.equal(out, result, `${name} ${JSON.stringify(args).slice(0, 60)}: unchanged`);
	}
	const { tools } = setup({ answer: { frame_shot: got("wide shot") } });
	const answer = await tools.frame_shot.handler(intent("medium shot"), top());
	assert.deepEqual(answer.warnings.map(row => row.code), ["SHOT_SIZE"]);
	assert.ok(answer.guide.camera, "with the guide on its first call");
}
console.log("PASS SHOT_SIZE tells a framing whose derivedSize is not the size asked, and nothing else");

// the coordinator's reply: a done task's Missing line, as written, once
{
	const task = (taskId, status, missing) => ({ taskId, title: `task ${taskId}`, status, ...(missing ? { summary: { reply: "r", missing: `Missing: ${missing}` } } : {}) });
	const tasks = [task("m1", "done", "the left hand does not reach the cup."), task("m2", "done"), task("m3", "running")];
	assert.equal(doneClaimCorrection("컵을 들었습니다.", tasks, "컵을 들어"), "\n\ntask m1: Missing: the left hand does not reach the cup.");
	assert.equal(doneClaimCorrection("컵을 들었습니다.", tasks, "컵을 들어"), null, "once");
	const quoted = [task("m4", "done", "no seat for the stool.")];
	assert.equal(doneClaimCorrection("Done. Missing: no seat for the stool.", quoted), null, "a reply that holds it word for word gets no copy");
	assert.equal(doneClaimCorrection("Still nothing.", quoted), null, "and it counts as told");
	assert.equal(doneClaimCorrection("task m3 is done.", [task("m3", "running"), task("m5", "done", "x.")]), "\n\n(Correction: task \"task m3\" has not finished; it is running.)\ntask m5: Missing: x.");
	// the writer's "Missing: none" is nothing to tell
	assert.equal(doneClaimCorrection("The motion is in.", [task("m8", "done", "none"), task("m9", "done", "None.")]), null);
	// a reply the user does not keep (a turn stopped for their next message) carries no Missing line and uses none up
	const stopped = [task("m6", "done", "the foot slides."), task("m7", "running")];
	assert.equal(doneClaimCorrection("The motion", stopped, "", { kept: false }), null);
	assert.equal(doneClaimCorrection("task m7 is done.", stopped, "", { kept: false }), "\n\n(Correction: task \"task m7\" has not finished; it is running.)", "a correction is still made");
	assert.equal(doneClaimCorrection("The motion is in.", stopped), "\n\ntask m6: Missing: the foot slides.", "the next reply carries it");
}
console.log("PASS the coordinator's reply ends with each done task's Missing line once, after any correction");

// a task's message names its report language in its header: no reminder; a user's message keeps its own
{
	const context = "<studio-context>\n{}\n</studio-context>";
	const msg = text => ({ role: "user", content: [{ type: "text", text: context }, { type: "text", text }] });
	const reminders = messages => budgetStudioRequest({ messages, systemPrompt: "" }).messages.flatMap(m => m.content).filter(p => p.text?.startsWith("[Reply in")).length;
	assert.equal(reminders([msg("<task id=\"t1\">\nYou are one of several tasks.\nThe user's message ..., as typed: \"컵을 들어\"\n</task>\n\n컵을 들어")]), 0);
	assert.equal(reminders([msg("컵을 들어")]), 1);
}
console.log("PASS a task's message gets no reply-language reminder; a user's Korean message keeps it");

// an older result that the budget shortens keeps its guide whole
{
	const prompt = { role: "user", content: [{ type: "text", text: "<studio-context>\n{}\n</studio-context>" }, { type: "text", text: "make it" }] };
	const out = [prompt];
	for (let i = 0; i < 44; i++) {
		out.push({ role: "assistant", content: [{ type: "toolCall", id: `c${i}`, name: "run_action", arguments: { action: "object.sculpt" } }] });
		out.push({ role: "toolResult", toolCallId: `c${i}`, toolName: "run_action", isError: false, content: [{ type: "text", text: JSON.stringify({ ok: true, receiptId: `00000000-0000-4000-8000-${String(i).padStart(12, "0")}`, pad: "x".repeat(12000), ...(i === 0 ? { guide: { build: GUIDES.build } } : {}) }) }] });
	}
	const results = budgetStudioRequest({ messages: out, systemPrompt: "" }).messages.filter(m => m.role === "toolResult"), first = results[0].content[0].text;
	assert.match(results[1].content[0].text, /more characters left out of this request/, "older results shrink");
	assert.ok(first.startsWith(JSON.stringify({ guide: { build: GUIDES.build } })), first.slice(0, 120));
	assert.match(first, /more characters left out of this request; ids: 00000000-0000-4000-8000-000000000000/);
}
console.log("PASS a result the budget shortens keeps its guide whole");
