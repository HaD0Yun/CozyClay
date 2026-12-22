import { existsSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
import { initScene, readScene } from "./file.mjs";
import { draft, runTool, shading } from "./tools.mjs";
import { takeHostSecret } from "../host-secret.mjs";

const usage = `cclay-scene <command> [--file scene/content.js] [--port 5196]
  cclay scene <command> [--file scene/content.js] [--port 5196]

  init                    create a starter module, never overwrite a file
  serve                   serve this trusted module locally and watch edits
  read [--find TEXT --context 2]   read source or matching lines and revision
  edit --revision HASH    read {"edits":[["find","replace"],...]} or {"find":"...","replace":"..."} from stdin
  write --revision HASH   read the full replacement JavaScript from stdin
  status [--inspect NAME --frames 0,24,48]   editor state or geometry only
  capture --out shot.jpg [--frame 48 | --frames 0,24,48,72]
  control                 read {"steps":[{"action":"shot.reset"},...]} from stdin: the editor's own controls ({} lists them)
  export [--height 720 --shot ID]   the film as an MP4 file, through the open editor
  --inspect NAME          measure a named root in each shot (repeat for more)
  edit and write also accept --frames 0,24,48,72 --out review.jpg
  config [--serve]        print MCP client settings for this file and port
  mcp [--serve]           stdio tools for this single trusted file

${draft}
${shading}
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
		frames: { type: "string" }, find: { type: "string" }, context: { type: "string" },
		inspect: { type: "string", multiple: true }, height: { type: "string" }, shot: { type: "string" },
		help: { type: "boolean", short: "h" },
	} });
	if (values.help || !positionals.length) return null;
	const [action] = positionals;
	if (positionals.length !== 1 || !["init", "serve", "read", "edit", "write", "status", "capture", "control", "export", "config", "mcp"].includes(action)) {
		throw new Error(usage);
	}
	const review = ["frames", "inspect", "out"];
	const specific = { read: ["find", "context"], status: ["frames", "inspect"], export: ["height", "shot"], capture: ["frame", ...review], edit: ["revision", ...review], write: ["revision", ...review], config: ["serve"], mcp: ["serve"] };
	for (const key of Object.keys(values)) {
		if (!["file", "port", ...(specific[action] ?? [])].includes(key)) throw new Error("Unexpected option: --" + key);
	}
	const port = Number(values.port ?? 5196);
	if (!Number.isInteger(port) || port < (action === "serve" || (action === "mcp" && values.serve) ? 0 : 1) || port > 65535) throw new Error("Invalid port.");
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
			// Only the process that owns this listener may forward its launch secret.
			const hostSecret = takeHostSecret();
			server = await serveScene({ ...options, hostSecret });
			options = { ...options, hostSecret, port: server.address().port };
			const url = "http://127.0.0.1:" + options.port + "/scene/";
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
	if (action === "read") {
		const args = {};
		if (options.find !== undefined) args.find = options.find;
		if (options.context !== undefined) args.context = Number(options.context);
		return runTool(options, "scene_read", args);
	}
	let args = {};
	if (action === "write" || action === "edit") {
		if (!revision) throw new Error("Supply --revision from scene read.");
		const data = await input();
		args = action === "edit" ? { ...JSON.parse(data), revision } : { source: data, revision };
	}
	if (action === "control") args = JSON.parse(await input());
	if (options.height !== undefined) args.height = Number(options.height);
	if (options.shot !== undefined) args.shotId = options.shot;
	if (options.frame !== undefined) args.frame = Number(options.frame);
	if (options.inspect) args.inspect = options.inspect;
	if (options.frames !== undefined) {
		if (!/^\d+(,\d+)*$/.test(options.frames)) throw new Error("Supply frame numbers separated by commas.");
		args.frames = options.frames.split(",").map(Number);
	}
	if (action === "capture" || (action !== "status" && args.frames)) {
		if (!options.out || existsSync(options.out)) throw new Error("Specify a new JPEG file with --out.");
	} else if (options.out) throw new Error("--out requires --frames.");
	const { image, ...result } = await runTool(options, "scene_" + action, args);
	if (image) {
		try {
			writeFileSync(options.out, Buffer.from(image, "base64"), { flag: "wx" });
			result.out = resolve(options.out);
		} catch (error) {
			if (!result.preview) throw error;
			result.preview.captureError = error.message;
		}
	}
	return result;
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
