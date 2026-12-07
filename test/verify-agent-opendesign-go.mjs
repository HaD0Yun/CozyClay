#!/usr/bin/env node
// OpenDesign Go provider verification against a local fake OpenAI-compatible server:
// 1. Registered in /agent/providers, /agent/logins, and /agent/models with default base URL
//    https://amr-link.open-design.ai/v1 and default chat models;
// 2. Connect a model api_key login emits the https://go.open-design.ai/ link, stores the key,
//    and marks opendesign-go signed in;
// 3. Live /v1/models refresh maps multimodal chat models, reads context/output budgets, and skips
//    non-text-output models; resolveModel refreshes on demand for newly served models;
// 4. Streaming turn through pi-ai openai-completions hits POST /v1/chat/completions with Bearer auth;
// 5. Connection test (POST /agent/providers/opendesign-go/test) returns ok for valid keys and
//    key_rejected for invalid keys.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const rootDir = mkdtempSync(join(tmpdir(), "cozyclay-opendesign-go-"));
process.env.COZYCLAY_CONFIG_DIR = join(rootDir, "config");
process.env.COZYCLAY_CODEX_AUTH_FILE = join(rootDir, "config", "codex-auth.json");
process.env.COZYCLAY_AGENT_SESSIONS_DIR = join(rootDir, "sessions");
delete process.env.OPENDESIGN_GO_API_KEY;
delete process.env.OPENDESIGN_GO_BASE_URL;

const [{ createAgentHandler }, keys, providers, { createAgentRunner }, { OPENDESIGN_GO_ID, refreshOpenDesignGo }] = await Promise.all([
	import("../bin/agent/agent-routes.mjs"),
	import("../bin/agent/provider-keys.mjs"),
	import("../bin/agent/providers.mjs"),
	import("../bin/agent/agent-runner.mjs"),
	import("../bin/agent/opendesign-go-provider.mjs"),
]);

let failures = 0;
const check = async (name, fn) => {
	try { await fn(); console.log(`PASS ${name}`); } catch (error) { failures += 1; console.log(`FAIL ${name} — ${error.stack || error.message}`); }
};
const listen = async (server) => { server.listen(0, "127.0.0.1"); await once(server, "listening"); return `http://127.0.0.1:${server.address().port}`; };
const close = async (server) => { const closed = once(server, "close"); server.close(); server.closeAllConnections(); await closed; };

function fakeGoServer({ key }) {
	const seen = [];
	const models = [
		{ id: "deepseek-v4.1-flash", object: "model", architecture: { input_modalities: ["text", "image"], output_modalities: ["text"] }, metadata: { context_limit: 1048000, output_budget: 128000 } },
		{ id: "custom-vision-model", object: "model", architecture: { input_modalities: ["text", "image"], output_modalities: ["text"] }, metadata: { context_limit: 262000, output_budget: 32000 } },
		{ id: "magi-2", object: "model", architecture: { input_modalities: ["text", "image"], output_modalities: ["video"] }, metadata: {} },
	];
	const chunk = (delta, finish = null) => `data: ${JSON.stringify({ id: "c1", object: "chat.completion.chunk", created: 0, model: "deepseek-v4.1-flash", choices: [{ index: 0, delta, finish_reason: finish }] })}\n\n`;
	const server = createServer(async (req, res) => {
		let body = "";
		for await (const part of req) body += part;
		const parsed = body ? JSON.parse(body) : null;
		seen.push({ method: req.method, url: req.url, authorization: req.headers.authorization, body: parsed });
		if (req.headers.authorization !== `Bearer ${key}`) {
			res.writeHead(401, { "content-type": "application/json" });
			res.end('{"error":{"message":"invalid api key"}}');
			return;
		}
		if (req.method === "GET" && req.url === "/v1/models") {
			res.writeHead(200, { "content-type": "application/json" });
			res.end(JSON.stringify({ object: "list", data: models }));
			return;
		}
		if (req.method === "POST" && req.url === "/v1/chat/completions") {
			if (parsed?.stream === false) {
				res.writeHead(200, { "content-type": "application/json" });
				res.end(JSON.stringify({ id: "c1", object: "chat.completion", model: parsed.model, choices: [{ index: 0, message: { role: "assistant", content: "OK" }, finish_reason: "stop" }] }));
				return;
			}
			res.writeHead(200, { "content-type": "text/event-stream" });
			res.write(chunk({ role: "assistant" }));
			res.write(chunk({ content: "Hello from " }));
			res.write(chunk({ content: "OpenDesign Go" }));
			res.write(chunk({}, "stop"));
			res.end("data: [DONE]\n\n");
			return;
		}
		res.writeHead(404);
		res.end();
	});
	return { server, seen };
}

const auth = { readStored() {}, writeStored() {}, logout() {}, status() { return { signedIn: false }; }, getAccessToken: async () => null };
const fake = fakeGoServer({ key: "go-secret-key" });
const fakeOrigin = await listen(fake.server);
const env = { OPENDESIGN_GO_BASE_URL: `${fakeOrigin}/v1` };

const defaultModels = await providers.createModels({ auth, keys, env: {} });
const models = await providers.createModels({ auth, keys, env });
const handler = createAgentHandler({ auth, models, liveHub: {}, port: () => sidecar.address().port, env });
const sidecar = createServer((req, res) => handler(req, res).catch((error) => { res.writeHead(500); res.end(error.message); }));
const origin = await listen(sidecar);
const request = async (path, init = {}) => {
	const response = await fetch(`${origin}${path}`, { ...init, headers: { origin, ...(init.body ? { "content-type": "application/json" } : {}) } });
	return { status: response.status, body: await response.json().catch(() => null) };
};

try {
	await check("default catalog points to https://amr-link.open-design.ai/v1", async () => {
		const listed = defaultModels.getModels(OPENDESIGN_GO_ID);
		assert.ok(listed.length >= 1);
		const flash = listed.find((entry) => entry.id === "deepseek-v4.1-flash");
		assert.ok(flash, "deepseek-v4.1-flash is in the default catalog");
		assert.equal(flash.baseUrl, "https://amr-link.open-design.ai/v1");
		assert.equal(flash.api, "openai-completions");
		assert.deepEqual(flash.input, ["text", "image"]);
	});

	await check("login flow prompts for API key with https://go.open-design.ai/ link and stores key", async () => {
		const logins = await request("/agent/logins");
		const entry = logins.body.providers.find((provider) => provider.id === OPENDESIGN_GO_ID);
		assert.ok(entry && !entry.connected);
		const started = await request("/agent/logins", { method: "POST", body: JSON.stringify({ providerId: OPENDESIGN_GO_ID, type: "api_key" }) });
		assert.equal(started.status, 200);
		let after = 0;
		let done = false;
		const seenEvents = [];
		while (!done) {
			const page = await request(`/agent/logins/${started.body.flowId}?after=${after}`);
			after = page.body.next;
			for (const item of page.body.events) {
				seenEvents.push(item);
				if (item.type === "prompt") await request(`/agent/logins/${started.body.flowId}/answer`, { method: "POST", body: JSON.stringify({ promptId: item.promptId, value: "go-secret-key" }) });
				if (item.type === "done") { assert.equal(item.ok, true); done = true; }
			}
		}
		assert.ok(seenEvents.some((item) => item.type === "event" && item.event?.links?.some((link) => link.url === "https://go.open-design.ai/")));
		const status = await request("/agent/providers");
		assert.ok(!JSON.stringify(status.body).includes("go-secret-key"), "API key never leaks in /agent/providers");
		assert.deepEqual(status.body.providers.find((provider) => provider.id === OPENDESIGN_GO_ID), { id: OPENDESIGN_GO_ID, label: "OpenDesign Go", authSource: "file", signedIn: true });
	});

	await check("live /v1/models refresh filters non-chat models and resolveModel refreshes on demand", async () => {
		const error = await refreshOpenDesignGo(models);
		assert.equal(error, null);
		const ids = models.getModels(OPENDESIGN_GO_ID).map((entry) => entry.id);
		assert.ok(ids.includes("deepseek-v4.1-flash") && ids.includes("custom-vision-model"));
		assert.ok(!ids.includes("magi-2"), "video-only model is excluded");
		const resolved = await providers.resolveModel("opendesign-go/custom-vision-model", { models });
		assert.equal(resolved.provider, OPENDESIGN_GO_ID);
		assert.equal(resolved.model.contextWindow, 262000);
		assert.equal(resolved.model.maxTokens, 32000);
	});

	await check("streaming turn hits POST /v1/chat/completions with Bearer auth", async () => {
		const runner = createAgentRunner({ models: await providers.createModels({ auth, keys, env }), tools: [] });
		const session = await runner.openSession("opendesign-go-turn", { surface: "workflow" });
		const frames = [];
		for await (const frame of session.start({ text: "Say hello", model: "opendesign-go/deepseek-v4.1-flash", effort: "none" })) frames.push(frame);
		await runner.close();
		assert.ok(frames.some((frame) => frame.type === "done"), JSON.stringify(frames));
		assert.ok(!frames.some((frame) => frame.type === "error"), JSON.stringify(frames));
		const reply = frames.filter((frame) => frame.type === "text.delta").map((frame) => frame.text).join("");
		assert.equal(reply, "Hello from OpenDesign Go");
		const chatCall = fake.seen.findLast((call) => call.method === "POST" && call.url === "/v1/chat/completions");
		assert.equal(chatCall.authorization, "Bearer go-secret-key");
		assert.equal(chatCall.body.model, "deepseek-v4.1-flash");
	});

	await check("connection test returns ok for valid key and key_rejected for bad key", async () => {
		const ok = await request(`/agent/providers/${OPENDESIGN_GO_ID}/test`, { method: "POST", body: JSON.stringify({}) });
		assert.equal(ok.status, 200);
		assert.equal(ok.body.result, "ok");
		assert.equal(ok.body.model, "deepseek-v4.1-flash");
		await request(`/agent/providers/${OPENDESIGN_GO_ID}`, { method: "PUT", body: JSON.stringify({ key: "wrong-key" }) });
		const bad = await request(`/agent/providers/${OPENDESIGN_GO_ID}/test`, { method: "POST", body: JSON.stringify({}) });
		assert.equal(bad.status, 200);
		assert.equal(bad.body.result, "key_rejected");
	});
} finally {
	await handler.close?.();
	await close(sidecar);
	await close(fake.server);
	rmSync(rootDir, { recursive: true, force: true });
}
if (failures) process.exit(1);
