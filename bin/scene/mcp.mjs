// Node-only stdio adapter for the same file-scoped commands as the CLI.
import { createInterface } from "node:readline";
import { tools, runTool } from "./tools.mjs";
import { createEditSession } from "./changes.mjs";
import { createParser } from "./syntax.mjs";
import { brief } from "./brief.mjs";
import { mcpUsage } from "../agent-usage.mjs";

const versions = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const reply = (id, result) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id, result }) + "\n");
const fail = (id, code, message) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id, error: { code, message } }) + "\n");
const text = value => ({ type: "text", text: JSON.stringify(value) });

async function call(options, params) {
	try {
		const { image, ...result } = await runTool(options, params?.name, params?.arguments);
		options.usage?.note(params?.name, { result });
		const content = [text(brief(params.name, result, options.session.told))];
		if (image) content.push({ type: "image", data: image, mimeType: result.mimeType ?? "image/jpeg" });
		return { content };
	} catch (error) {
		options.usage?.note(params?.name, { error });
		return { isError: true, content: [{ type: "text", text: error.message }] };
	}
}

export async function runSceneMcp(options) {
	const parser = createParser();
	const session = { receipts: new Map(), told: {} }, usage = options.telemetry && mcpUsage(options.telemetry);
	try { await serve({ ...options, validate: parser.validate, prepare: createEditSession(), session, usage }); }
	finally {
		parser.dispose();
		await usage?.close();
	}
}

const READS = new Set(tools.filter(tool => tool.annotations.readOnlyHint).map(tool => tool.name));
const AT_ONCE = 8;

/**
 * Reads that come together run together: pictures of three frames are asked for in one answer of the agent. A change
 * runs alone, after what came before it and ahead of what comes after.
 */
export function inOrder() {
	const running = new Set();
	let change = Promise.resolve();
	return {
		async start(name, work) {
			while (running.size >= AT_ONCE) await Promise.race(running);
			const reads = READS.has(name), before = reads ? change : Promise.all(running);
			const run = before.then(work).finally(() => running.delete(run));
			running.add(run);
			if (!reads) change = run;
		},
		idle: () => Promise.all(running),
	};
}

async function serve(options) {
	const calls = inOrder();
	const input = createInterface({ input: process.stdin, crlfDelay: Infinity, terminal: false });
	let initialized = false;
	for await (const line of input) {
		let request;
		try { request = JSON.parse(line); }
		catch { fail(null, -32700, "Parse error"); continue; }
		if (request?.jsonrpc !== "2.0" || typeof request.method !== "string") {
			if (request?.jsonrpc !== "2.0" || (!request.result && !request.error)) fail(null, -32600, "Invalid Request");
			continue;
		}
		const { method, id, params } = request;
		if (id === undefined) continue;
		if (typeof id !== "number" && typeof id !== "string") { fail(null, -32600, "Invalid Request"); continue; }
		if (method === "initialize") {
			initialized = true;
			options.usage?.client(params?.clientInfo?.name);
			reply(id, {
				protocolVersion: versions.includes(params?.protocolVersion) ? params.protocolVersion : versions[0],
				capabilities: { tools: {} }, serverInfo: { name: "cozyclay-scene", version: "1.0.0" },
				instructions: "One Three.js scene file, open in an editor beside you. Every save answers with a picture of the frames you name. Say little between calls and close with one or two short lines. The user waits before an empty view until your first save: call scene_write right away, without a plan, and decide each thing as you write it.",
			});
		} else if (method === "ping") reply(id, {});
		else if (!initialized) fail(id, -32600, "Initialize first");
		else if (method === "tools/list") reply(id, { tools });
		else if (method === "tools/call") await calls.start(params?.name, async () => reply(id, await call(options, params)));
		else fail(id, -32601, "Method not found");
	}
	await calls.idle();
}
