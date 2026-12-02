#!/usr/bin/env node
// #1473: an OpenAI-compatible answer cut short, against a local fake server that answers each chat request from a
// script, through the agent runner:
// 1. a "length" stop in the middle of a tool call's arguments, and a stream that ends in the middle of one without its
//    finish reason: the partial call never reaches the tool; the request is asked once more with a note to answer
//    shorter, and the turn completes;
// 2. a second cut-short answer in the same turn stops it as a truncated error with an actionable message, after
//    exactly one recovery attempt; a reply cut short after some text alone still completes;
// 3. a tool call applied before the cut is never run again by the recovery, and its result stays in the context the
//    recovery sends; a 400, a 429 and a dropped connection keep their own handling (no recovery note, no truncated code).
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const rootDir = mkdtempSync(join(tmpdir(), "cozyclay-truncation-1473-"));
process.env.COZYCLAY_CONFIG_DIR = join(rootDir, "config");
process.env.COZYCLAY_CODEX_AUTH_FILE = join(rootDir, "config", "codex-auth.json");
process.env.COZYCLAY_AGENT_SESSIONS_DIR = join(rootDir, "sessions");

let failures = 0;
const check = async (name, fn) => {
	try { await fn(); console.log(`PASS ${name}`); } catch (error) { failures += 1; console.log(`FAIL ${name} — ${error.stack || error.message}`); }
};

// Each chat request takes the next answer of `script`: "call" (a whole place_cube call), "length" (a call whose
// arguments stop half way, then the output limit), "cut" (the same call, then the stream ends with no finish reason),
// "length-text" (some text, then the output limit), "reply", "400", "429" (asks to retry at once), "drop" (closes the
// connection before any answer).
const seen = [];
let script = [];
const chunk = (delta, finish = null) => `data: ${JSON.stringify({ id: "c1", object: "chat.completion.chunk", created: 0, model: "fake-llama", choices: [{ index: 0, delta, finish_reason: finish }] })}\n\n`;
const callDelta = (id, args) => ({ tool_calls: [{ index: 0, id, type: "function", function: { name: "place_cube", arguments: args } }] });
const server = createServer(async (req, res) => {
	let body = "";
	for await (const part of req) body += part;
	if (req.method === "GET" && req.url === "/v1/models") {
		res.writeHead(200, { "content-type": "application/json" });
		res.end(JSON.stringify({ object: "list", data: [{ id: "fake-llama", object: "model" }] }));
		return;
	}
	if (req.method !== "POST" || req.url !== "/v1/chat/completions") { res.writeHead(404); res.end(); return; }
	seen.push(JSON.parse(body));
	const mode = script.shift() ?? "reply";
	if (mode === "drop") { req.socket.destroy(); return; }
	if (mode === "400") { res.writeHead(400, { "content-type": "application/json" }); res.end(JSON.stringify({ error: { message: "Invalid request: bad tool schema", type: "invalid_request_error" } })); return; }
	if (mode === "429") { res.writeHead(429, { "content-type": "application/json", "retry-after": "0" }); res.end(JSON.stringify({ error: { message: "Rate limit reached, too many requests" } })); return; }
	const parts = {
		call: [[callDelta(`call_${seen.length}`, "{\"name\":")], [callDelta(undefined, "\"cube-a\",\"size\":2}")], [{}, "tool_calls"]],
		length: [[callDelta(`call_${seen.length}`, "{\"name\":\"cube-")], [callDelta(undefined, "b\",\"si")], [{}, "length"]],
		cut: [[callDelta(`call_${seen.length}`, "{\"name\":\"cube-")], [callDelta(undefined, "b\",\"si")]],
		"length-text": [[{ content: "partial" }], [{}, "length"]],
		reply: [[{ content: "All done" }], [{}, "stop"]],
	}[mode];
	res.writeHead(200, { "content-type": "text/event-stream" });
	res.write(chunk({ role: "assistant" }));
	for (const [delta, finish] of parts) res.write(chunk(delta, finish));
	res.end("data: [DONE]\n\n");
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
const base = `http://127.0.0.1:${server.address().port}`;
mkdirSync(process.env.COZYCLAY_CONFIG_DIR, { recursive: true });
writeFileSync(join(process.env.COZYCLAY_CONFIG_DIR, "auth.json"), JSON.stringify({ "openai-compatible": { type: "api_key", key: "", env: { OPENAI_COMPATIBLE_BASE_URL: base } } }));

const [keys, providers, { createAgentRunner }, { TRUNCATED_MESSAGE }] = await Promise.all([
	import("../bin/agent/provider-keys.mjs"),
	import("../bin/agent/providers.mjs"),
	import("../bin/agent/agent-runner.mjs"),
	import("../bin/agent/agent-stream.mjs"),
]);
const auth = { readStored() {}, writeStored() {}, logout() {}, status() { return { signedIn: false }; }, getAccessToken: async () => null };

/** One turn with `answers` as the server's script; returns its frames, the requests it sent and the tool's calls. */
async function turn(answers) {
	script = [...answers];
	const before = seen.length, applied = [];
	const placeCube = {
		name: "place_cube", label: "Place cube", description: "Places a cube in the scene.",
		parameters: { type: "object", properties: { name: { type: "string" }, size: { type: "number" } }, required: ["name", "size"], additionalProperties: false },
		handler: async (args) => { applied.push(structuredClone(args)); return { placed: args.name }; },
	};
	const runner = createAgentRunner({ models: await providers.createModels({ auth, keys, env: {} }), tools: [placeCube] });
	const session = await runner.openSession(`truncation-1473-${Math.random()}`, { surface: "workflow" });
	const frames = [];
	for await (const frame of session.start({ text: "place two cubes", model: "openai-compatible/fake-llama" })) frames.push(frame);
	await runner.close();
	return { frames, requests: seen.slice(before), applied, left: script.length };
}
const NOTE = /cut off at the output limit/;
const noted = (request) => request.messages.some((message) => message.role === "user" && NOTE.test(JSON.stringify(message.content)));
const text = (frames) => frames.filter((frame) => frame.type === "text.delta").map((frame) => frame.text).join("");

await check("a length stop mid tool arguments: no partial call reaches the tool; one shorter try completes the turn", async () => {
	const { frames, requests, applied } = await turn(["length", "reply"]);
	assert.deepEqual(applied, [], "the partial call never ran");
	assert.ok(!frames.some((frame) => frame.type === "tool.start" || frame.type === "tool.done"), JSON.stringify(frames));
	assert.ok(!frames.some((frame) => frame.type === "error"), JSON.stringify(frames));
	assert.ok(frames.some((frame) => frame.type === "done"));
	assert.equal(requests.length, 2);
	assert.equal(noted(requests[0]), false);
	assert.equal(noted(requests[1]), true, "the second request asks for a shorter answer");
	assert.ok(!requests[1].messages.some((message) => message.tool_calls), "the cut call is not in the recovery's context");
	assert.match(text(frames), /All done$/);
});

await check("a stream that ends mid tool arguments without a finish reason: no partial call runs; one shorter try completes", async () => {
	const { frames, requests, applied } = await turn(["cut", "reply"]);
	assert.deepEqual(applied, []);
	assert.ok(!frames.some((frame) => frame.type === "error"), JSON.stringify(frames));
	assert.equal(requests.length, 2);
	assert.equal(noted(requests[1]), true);
});

await check("a second cut-short answer stops the turn as truncated with an actionable message, after one recovery", async () => {
	for (const answers of [["length", "length", "reply"], ["cut", "length", "reply"], ["length", "cut", "reply"]]) {
		const { frames, requests, applied, left } = await turn(answers);
		assert.deepEqual(applied, [], answers.join());
		assert.equal(requests.length, 2, `exactly one recovery attempt (${answers.join()})`);
		assert.equal(left, 1);
		const error = frames.find((frame) => frame.type === "error");
		assert.equal(error?.code, "truncated", JSON.stringify(frames));
		assert.equal(error.message, TRUNCATED_MESSAGE);
		assert.match(error.message, /Work already done is kept\. Ask for a smaller next step/);
		assert.ok(frames.at(-1).type === "done");
	}
});

await check("a reply cut short after some text alone still completes, with no recovery", async () => {
	const { frames, requests } = await turn(["length-text"]);
	assert.ok(!frames.some((frame) => frame.type === "error"), JSON.stringify(frames));
	assert.equal(requests.length, 1);
	assert.equal(text(frames), "partial");
});

await check("a tool call applied before the cut is never replayed; its result stays in the recovery's context", async () => {
	const done = await turn(["call", "length", "reply"]);
	assert.deepEqual(done.applied, [{ name: "cube-a", size: 2 }], "the applied call ran once, the cut one never");
	assert.equal(done.requests.length, 3);
	assert.ok(!done.frames.some((frame) => frame.type === "error"), JSON.stringify(done.frames));
	assert.equal(done.frames.filter((frame) => frame.type === "tool.done" && frame.ok).length, 1);
	const recovery = done.requests[2];
	assert.equal(noted(recovery), true);
	assert.equal(recovery.messages.filter((message) => message.role === "tool").length, 1, "the applied call's result is sent, once");
	const calls = recovery.messages.flatMap((message) => message.tool_calls ?? []);
	assert.equal(calls.length, 1, "only the applied call is in the context, not the cut one");
	assert.equal(recovery.messages.find((message) => message.role === "tool").tool_call_id, calls[0].id);
	const stopped = await turn(["call", "cut", "cut"]);
	assert.equal(stopped.applied.length, 1, "a stopped turn did not replay the applied call either");
	assert.equal(stopped.frames.find((frame) => frame.type === "error")?.code, "truncated");
	assert.equal(stopped.frames.filter((frame) => frame.type === "tool.done" && frame.ok).length, 1, "the completed work is reported done");
});

await check("a 400, a 429 and a dropped connection keep their own handling", async () => {
	const invalid = await turn(["400"]);
	assert.equal(invalid.requests.length, 1, "an invalid request is not retried");
	const error = invalid.frames.find((frame) => frame.type === "error");
	assert.ok(error && error.code !== "truncated", JSON.stringify(invalid.frames));
	assert.match(error.message, /bad tool schema/);
	for (const answers of [["429", "reply"], ["drop", "reply"]]) {
		const { frames, requests } = await turn(answers);
		assert.ok(!frames.some((frame) => frame.type === "error"), `${answers[0]}: ${JSON.stringify(frames)}`);
		assert.equal(requests.length, 2, `${answers[0]} is retried by the transient policy`);
		assert.ok(!requests.some(noted), `${answers[0]} gets no recovery note`);
		assert.equal(text(frames), "All done");
	}
});

const closed = once(server, "close");
server.close(); server.closeAllConnections();
await closed;
rmSync(rootDir, { recursive: true, force: true });
if (failures) { console.error(`${failures} truncation recovery check(s) failed`); process.exit(1); }
console.log("verify-agent-truncation-recovery: all checks passed");
