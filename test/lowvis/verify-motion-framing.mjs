#!/usr/bin/env node
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fauxAssistantMessage, fauxText, fauxToolCall } from "@earendil-works/pi-ai/providers/faux";
import { createAgentRunner } from "../../bin/agent/agent-runner.mjs";
import { createMotionDoor } from "../../bin/agent/motion-door.mjs";
import { linkMotionFraming } from "../../bin/agent/motion-framing.mjs";
import { STUDIO_TOOL_SCHEMAS } from "../../src/studio-agent-protocol.js";
import { createFakeModel } from "../fixtures/fake-model.mjs";

const ids = ["one", "new-two"], install = { ok: true, installed: true, characters: ids };
const args = { subjectIds: "motion", framing: { intent: { size: "medium-wide shot", view: "front", level: "eye" } }, over: "shot" };
const calls = [];
const frame = { name: "frame_shot", description: "Frame the cast", parameters: STUDIO_TOOL_SCHEMAS.frame_shot, handler: async (input, call) => {
	calls.push([input, call?.toolCallId]);
	return { ok: true, receiptId: "shot-1", look: { revision: 2 } };
} };
let scene = "first";
const [shot, result, edit] = linkMotionFraming([frame, { name: "motion_result", handler: value => value }, { name: "undo_edit", handler: () => ({ ok: true }) }], () => scene);
const refused = () => assert.rejects(shot.handler(args), { code: "NO_MOTION_CAST" });
await refused();
for (const unavailable of [{ ...install, draft: true }, { ...install, installed: false }, { ...install, characters: [] }, { ...install, ok: false }]) {
	await result.handler(unavailable);
	await refused();
}
await result.handler(install, { signal: AbortSignal.abort() });
await refused();
await result.handler(Promise.resolve().then(() => { scene = "other"; return install; }));
await refused();
await result.handler(install);
await edit.handler();
await refused();
await result.handler(install);
scene = "second";
await refused();
assert.deepEqual(calls, []);
await result.handler(install);
await shot.handler({ ...args, subjectIds: ["one"] });
await refused();
assert.deepEqual(calls.pop()[0].subjectIds, ["one"]);
assert.equal(frame.parameters.properties.subjectIds.type, "array");

// Exercise the real Pi argument validator, ordered tool execution, and the live
// motion door. The writer decides its cast after the agent has sent the camera.
const dir = mkdtempSync(join(tmpdir(), "cozyclay-motion-shot-"));
process.env.COZYCLAY_AGENT_SESSIONS_DIR = dir;
const fake = createFakeModel(), runner = createAgentRunner({ models: fake.models, fauxProvider: fake.fauxProvider });
try {
	let release;
	const waiting = new Promise(resolve => { release = resolve; });
	const door = createMotionDoor({ background: true, mark: async () => {}, rollback: async () => true, run: async ({ onScene, exclusive }) => {
		onScene({ characters: [], objects: [] });
		await waiting;
		return exclusive(async () => ({ characterIds: ids, objectIds: [], installed: true, frames: 240, report: "Installed", missing: "none" }));
	} });
	const tools = door.with([frame]);
	fake.fauxProvider.setResponses([
		fauxAssistantMessage([fauxToolCall("motion", { request: "two people greet" }, { id: "start" })]),
		async () => {
			release();
			return fauxAssistantMessage([fauxToolCall("motion_result", {}, { id: "result" }), fauxToolCall("frame_shot", args, { id: "shot" })]);
		},
		fauxAssistantMessage([fauxText("Done")]),
	]);
	const session = await runner.openSession("motion-shot");
	const frames = [];
	for await (const e of session.start({ text: "greet in one shot", model: "faux/scripted", tools, unfinished: door.unfinished })) frames.push(e);
	assert.deepEqual(frames.filter(e => e.type === "error"), []);
	assert.deepEqual(calls, [[{ ...args, subjectIds: ids }, "shot"]]);
	assert.equal(frames.find(e => e.type === "tool.done" && e.callId === "shot")?.result?.look?.revision, 2);
	await assert.rejects(tools[0].handler(args), { code: "NO_MOTION_CAST" });
} finally {
	await runner.close();
	rmSync(dir, { recursive: true, force: true });
}
console.log("PASS a direct shot can use the immediately preceding installed motion cast in the same model reply");
