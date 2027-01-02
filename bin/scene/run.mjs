import { randomBytes } from "node:crypto";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
import { replaceSource } from "./changes.mjs";
import { initScene, openScene } from "./file.mjs";
import { runTool } from "./tools.mjs";
import { guide, helpers } from "./guide.mjs";
import { takeHostSecret } from "../host-secret.mjs";
import { cliUsage } from "../agent-usage.mjs";

const help = `cclay-scene <command> [--file scene/content.js] [--port 5196]
  cclay scene <command> [--file scene/content.js] [--port 5196]

  init                    create a starter module, never overwrite a file
  serve                   serve this trusted module locally and watch edits
  read [--find TEXT --context 2]   read source or matching lines and revision
  edit --revision HASH    read {"edits":[["find","replace"],...]} or {"find":"...","replace":"..."} from stdin
  write --revision HASH   read the full replacement JavaScript from stdin
  status [--inspect NAME --frames 0,24,48]   editor state or geometry only
  capture --out shot.jpg [--frame 48 | --frames 0,24,48,72 | --reference environment]
  control                 read {"steps":[{"action":"shot.reset"},...]} from stdin (empty stdin or {} lists all actions)
  export [--height 720 --shotId ID | --shot ID]   the film as an MP4 file, through the open editor
  --inspect NAME          measure a named root in each shot (repeat for more)
  edit and write also accept --frames 0,24,48,72 --out review.jpg
  config [--serve]        print MCP client settings for this file and port
  mcp [--serve]           stdio tools for this single trusted file, --serve with its own editor (cclay mcp)

${guide}
${helpers}
A saved module executes in the preview. Only connect agents you trust.`;

function cliEditSession(file) {
	const statePath = join(tmpdir(), "cozyclay-scene-retry-" + openScene(file).scope + ".json");
	const clear = () => rmSync(statePath, { force: true });
	const save = entry => writeFileSync(statePath, JSON.stringify(entry), { mode: 0o600 });
	const load = () => { try { return JSON.parse(readFileSync(statePath, "utf8")); } catch { return null; } };
	const token = () => randomBytes(6).toString("hex");
	function prepare({ source, revision }, args) {
		let edits = args.edits ?? [args];
		if (args.retry !== undefined) {
			const pending = load();
			if (!pending || args.retry !== pending.token || pending.revision !== revision) {
				clear();
				throw new Error("Expired edit retry. Send the full batch against the current revision.");
			}
			if (pending.source !== undefined) {
				const corrected = replaceSource(pending.source, edits);
				clear();
				return { source: corrected, edits };
			}
			if (!args.edits || edits.length !== pending.missed.length) {
				throw new Error("Retry needs exactly " + pending.missed.length + " corrected edits.");
			}
			const repaired = pending.edits.slice();
			pending.missed.forEach((index, i) => { repaired[index] = edits[i]; });
			edits = repaired;
		}
		clear();
		try { return { source: replaceSource(source, edits), edits }; }
		catch (error) {
			if (error.missed && JSON.stringify(edits).length <= 1024 * 1024) {
				const numbers = error.missed.map(i => i + 1).join(", ");
				const code = token();
				save({ revision, token: code, edits, missed: error.missed.slice() });
				error.message += '\nSame revision. Send retry:"' + code + '" and edits for ONLY ' + numbers +
					" in that order. All other matches will be rechecked.";
			}
			throw error;
		}
	}
	prepare.keep = (revision, source, error) => {
		const code = token();
		save({ revision, token: code, source });
		error.message += '\nYour version is kept. Send scene_edit with revision:"' + revision.slice(0, 8) + '", retry:"' + code +
			'" and only the edits that correct it. They apply to your version.';
		return error;
	};
	return prepare;
}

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
		frame: { type: "string" }, out: { type: "string" }, serve: { type: "boolean" }, reference: { type: "string" },
		frames: { type: "string" }, find: { type: "string" }, context: { type: "string" },
		inspect: { type: "string", multiple: true }, height: { type: "string" }, shot: { type: "string" }, shotId: { type: "string" },
		help: { type: "boolean", short: "h" },
	} });
	if (values.help || !positionals.length) return null;
	const [action] = positionals;
	if (positionals.length !== 1 || !["init", "serve", "read", "edit", "write", "status", "capture", "control", "export", "config", "mcp"].includes(action)) {
		throw new Error(help);
	}
	const review = ["frames", "inspect", "out"];
	const specific = { read: ["find", "context"], status: ["frames", "inspect"], export: ["height", "shot", "shotId"], capture: ["frame", "reference", ...review], edit: ["revision", ...review], write: ["revision", ...review], config: ["serve"], mcp: ["serve"] };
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
		openScene(file);
		const entry = fileURLToPath(new URL("./cli.mjs", import.meta.url));
		const args = [entry, "mcp", ...(options.serve ? ["--serve"] : []), "--file", file, "--port", String(options.port)];
		return { mcpServers: { "cozyclay-scene": { command: process.execPath, args } } };
	}
	if (action === "serve") {
		const { serveScene } = await import("./serve.mjs");
		const server = await serveScene({ ...options, hostSecret: takeHostSecret() });
		console.log("http://127.0.0.1:" + server.address().port + "/scene/");
		return;
	}
	if (action === "mcp") {
		openScene(file);
		const { runSceneMcp } = await import("./mcp.mjs");
		if (!options.serve) return runSceneMcp(options);
		const { clientPreview } = await import("./preview.mjs");
		// Only the process that owns this listener may forward its launch secret.
		const hostSecret = takeHostSecret(), preview = clientPreview({ ...options, hostSecret });
		try { await runSceneMcp({ ...options, hostSecret, openPreview: preview.open }); }
		finally { preview.close(); }
		return;
	}
	if (action === "read") {
		const args = {};
		if (options.find !== undefined) args.find = options.find;
		if (options.context !== undefined) args.context = Number(options.context);
		return runTool(options, "scene_read", args);
	}
	let args = {}, prepare;
	if (action === "write" || action === "edit") {
		const data = await input();
		if (action === "edit") {
			const parsed = JSON.parse(data);
			const rev = revision ?? parsed?.revision;
			if (!rev) throw new Error("Supply --revision from scene read.");
			args = { ...parsed, revision: rev };
		} else {
			if (!revision) throw new Error("Supply --revision from scene read.");
			args = { source: data, revision };
		}
		prepare = cliEditSession(file);
	}
	if (action === "control") {
		const raw = (await input()).trim();
		args = raw ? JSON.parse(raw) : {};
	}
	if (options.height !== undefined) args.height = Number(options.height);
	if (options.shot !== undefined && options.shotId !== undefined && options.shot !== options.shotId) throw new Error("Choose either --shotId or --shot.");
	if (options.shotId !== undefined) args.shotId = options.shotId;
	else if (options.shot !== undefined) args.shotId = options.shot;
	if (options.frame !== undefined) args.frame = Number(options.frame);
	if (options.reference !== undefined) args.reference = options.reference;
	if (options.inspect) args.inspect = options.inspect;
	if (options.frames !== undefined) {
		if (!/^\d+(,\d+)*$/.test(options.frames)) throw new Error("Supply frame numbers separated by commas.");
		args.frames = options.frames.split(",").map(Number);
	}
	if (action === "capture" || (action !== "status" && args.frames)) {
		if (!options.out || existsSync(options.out)) throw new Error("Specify a new JPEG file with --out.");
	} else if (options.out) throw new Error("--out requires --frames.");
	if (action === "status" && args.frames && !args.inspect) throw new Error("Supply --inspect to measure objects at these frames, or use capture.");
	const { image, ...result } = await runTool({ ...options, ...(prepare ? { prepare } : {}) }, "scene_" + action, args);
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

/** `reportLaunch(command)` gives what a page of the editor this run serves is reported with, `telemetry` what its use is. */
export async function runScene(argv, { reportLaunch, telemetry } = {}) {
	let usage;
	try {
		const options = parse(argv);
		if (!options) { console.log(help); return; }
		if (telemetry && !["init", "serve", "config", "mcp"].includes(options.action)) usage = cliUsage(telemetry, options.action);
		const result = await execute({ ...options, telemetry, onOpen: reportLaunch?.(options.action) });
		usage?.done({ result });
		if (result) console.log(JSON.stringify(result));
	} catch (error) {
		usage?.done({ error });
		console.error(error.message);
		process.exitCode = 1;
	}
}
