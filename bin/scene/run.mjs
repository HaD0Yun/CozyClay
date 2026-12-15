import { writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
import { initScene, readScene } from "./file.mjs";
import { runTool } from "./tools.mjs";

const usage = `cclay-scene <command> [--file scene/content.js] [--port 5196]
  cclay scene <command> [--file scene/content.js] [--port 5196]

  init                    create a starter module, never overwrite a file
  serve                   serve this trusted module locally and watch edits
  read                    print {revision, source} as JSON
  edit --revision HASH    read {"find":"...","replace":"..."} from stdin
  write --revision HASH   read the full replacement JavaScript from stdin
  status                  report the open editor, objects, cuts and errors
  capture --out shot.jpg [--frame 48]  save a shot without moving the playhead
  config [--serve]        print MCP client settings for this file and port
  mcp [--serve]           stdio tools for this single trusted file

A saved module executes in the preview. Only connect agents you trust.`;

async function input() {
	const bytes = [];
	let size = 0;
	for await (const chunk of process.stdin) {
		if ((size += chunk.length) > 8 * 1024 * 1024) throw new Error("Input too large.");
		bytes.push(chunk);
	}
	return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(Buffer.concat(bytes));
}

function parse(argv) {
	const { values, positionals } = parseArgs({ args: argv, allowPositionals: true, options: {
		file: { type: "string" }, port: { type: "string" }, revision: { type: "string" },
		frame: { type: "string" }, out: { type: "string" }, serve: { type: "boolean" },
		help: { type: "boolean", short: "h" },
	} });
	if (values.help || !positionals.length) return null;
	const [action] = positionals;
	if (positionals.length !== 1 || !["init", "serve", "read", "edit", "write", "status", "capture", "config", "mcp"].includes(action)) {
		throw new Error(usage);
	}
	const specific = { capture: ["frame", "out"], edit: ["revision"], write: ["revision"], config: ["serve"], mcp: ["serve"] };
	for (const key of Object.keys(values)) {
		if (!["file", "port", ...(specific[action] ?? [])].includes(key)) throw new Error("Unexpected option: --" + key);
	}
	const port = Number(values.port ?? 5196);
	if (!Number.isInteger(port) || port < (action === "serve" ? 0 : 1) || port > 65535) throw new Error("Invalid port.");
	return { ...values, action, file: resolve(values.file ?? "scene/content.js"), port };
}

async function execute(options) {
	const { action, file, revision } = options;
	if (action === "init") return { file, revision: initScene(file).revision };
	if (action === "config") {
		readScene(file);
		const entry = fileURLToPath(new URL("./cli.mjs", import.meta.url));
		const args = [entry, "mcp", ...(options.serve ? ["--serve"] : []), "--file", file, "--port", String(options.port)];
		return { mcpServers: { "cozyclay-scene": { command: process.execPath, args } } };
	}
	if (action === "serve" || action === "mcp") {
		let server;
		if (action === "serve" || options.serve) {
			const { serveScene } = await import("./serve.mjs");
			server = await serveScene(options);
			const url = "http://127.0.0.1:" + server.address().port + "/scene/";
			if (action === "serve") { console.log(url); return; }
			console.error(url);
		} else readScene(file);
		try {
			const { runSceneMcp } = await import("./mcp.mjs");
			await runSceneMcp(options);
		} finally {
			server?.close();
			server?.closeAllConnections();
		}
		return;
	}
	if (action === "capture") {
		if (!options.out) throw new Error("Specify a new JPEG file with --out.");
		const { image, ...result } = await runTool(options, "scene_capture", options.frame === undefined ? {} : { frame: Number(options.frame) });
		writeFileSync(options.out, Buffer.from(image, "base64"), { flag: "wx" });
		return { ...result, out: resolve(options.out) };
	}
	if (action === "write" || action === "edit") {
		if (!revision) throw new Error("Supply --revision from scene read.");
		const data = await input();
		const change = action === "edit" ? JSON.parse(data) : { source: data };
		return runTool(options, "scene_" + action, { ...change, revision });
	}
	return runTool(options, "scene_" + action);
}

export async function runScene(argv) {
	try {
		const options = parse(argv);
		if (!options) { console.log(usage); return; }
		const result = await execute(options);
		if (result) console.log(JSON.stringify(result));
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
