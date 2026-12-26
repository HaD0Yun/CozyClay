// Node-only stdio adapter for the same file-scoped commands as the CLI.
import { createInterface } from "node:readline";
import { tools, runTool } from "./tools.mjs";
import { createEditSession } from "./changes.mjs";
import { createParser } from "./syntax.mjs";

const versions = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const reply = (id, result) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id, result }) + "\n");
const fail = (id, code, message) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id, error: { code, message } }) + "\n");
const text = value => ({ type: "text", text: JSON.stringify(value) });

async function call(options, params) {
	try {
		const { image, ...result } = await runTool(options, params?.name, params?.arguments);
		const content = [text(result)];
		if (image) content.push({ type: "image", data: image, mimeType: result.mimeType ?? "image/jpeg" });
		return { content };
	} catch (error) {
		return { isError: true, content: [{ type: "text", text: error.message }] };
	}
}

export async function runSceneMcp(options) {
	const parser = createParser();
	const session = { receipts: new Map() };
	try { await serve({ ...options, validate: parser.validate, prepare: createEditSession(), session }); }
	finally { parser.dispose(); }
}

async function serve(options) {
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
			reply(id, {
				protocolVersion: versions.includes(params?.protocolVersion) ? params.protocolVersion : versions[0],
				capabilities: { tools: {} }, serverInfo: { name: "cozyclay-scene", version: "1.0.0" },
				instructions: "One trusted Three.js file. Read with find for focused edits. Send scene_edit with edits:[[find,replace],...] and frames to see the result in one call. Use scene_status with inspect and frames for geometry without images. A connected status or edit returns a receipt that scene_status can reuse for the same state without another editor round trip. Keep root.userData.cozyId stable. Save visible milestones separately.",
			});
		} else if (method === "ping") reply(id, {});
		else if (!initialized) fail(id, -32600, "Initialize first");
		else if (method === "tools/list") reply(id, { tools });
		else if (method === "tools/call") reply(id, await call(options, params));
		else fail(id, -32601, "Method not found");
	}
}
