import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ensureMcpRuntime } from "../mcp-runtime.mjs";
import { LiveCliError } from "./client.mjs";

export class UsageError extends Error {}

export function jsonFlag(flags, key) {
	let parsed;
	try {
		parsed = JSON.parse(String(flags.get(key)));
	} catch (error) {
		throw new UsageError(`${key} is not valid JSON: ${error.message}`);
	}
	if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed)) throw new UsageError(`${key} must be a JSON object`);
	return parsed;
}

/** Read large JSON outside argv, before connecting to the live hub. */
export function commandArguments(flags) {
	if (flags.has("--args") && flags.has("--args-file")) throw new UsageError("give only one of --args or --args-file");
	const file = flags.get("--args-file");
	const stdin = flags.get("--args") === "-";
	if (file !== undefined || stdin) {
		let text;
		try {
			text = readFileSync(stdin ? 0 : String(file), "utf8");
		} catch (error) {
			throw new UsageError(`could not read ${stdin ? "stdin" : file}: ${error.message}`);
		}
		return jsonFlag(new Map([["--args", text]]), "--args");
	}
	return flags.has("--args") ? jsonFlag(flags, "--args") : {};
}

/** `--op` for one operation or a list of them, `-f` for a file holding either;
 * `{ "ops": [...] }` additionally carries collisionPolicy. */
export function operationArguments(flags, verb, UsageError) {
	const file = flags.get("-f") ?? flags.get("--file");
	const hasFile = file !== undefined;
	const hasInline = flags.has("--op");
	if (hasFile === hasInline) throw new UsageError(`${verb} needs exactly one of --op '<json>' or -f ops.json`);
	let raw;
	if (hasFile) {
		try {
			raw = readFileSync(String(file), "utf8");
		} catch (error) {
			throw new UsageError(`could not read ${file}: ${error.message}`);
		}
	} else {
		raw = String(flags.get("--op"));
	}
	let parsed;
	try {
		parsed = JSON.parse(raw);
	} catch (error) {
		throw new UsageError(`${hasFile ? String(file) : "--op"} is not valid JSON: ${error.message}`);
	}
	if (Array.isArray(parsed)) return { ops: parsed };
	if (parsed !== null && typeof parsed === "object") return Array.isArray(parsed.ops) ? parsed : { ops: [parsed] };
	throw new UsageError(`${verb} expects one operation object, an array of them, or { "ops": [ … ] }`);
}

const PKG_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** The project serializer, from this checkout or, in an installed package that
 * has no `three`, from the staged MCP runtime. Resolved at call time. */
async function loadProjectSerializer() {
	const url = existsSync(join(PKG_ROOT, ".git"))
		? pathToFileURL(join(PKG_ROOT, "mcp", "project-camera.mjs"))
		: pathToFileURL(join(await ensureMcpRuntime(), "mcp", "project-camera.mjs"));
	return (await import(url.href)).serializeSavedProject;
}

/** Save the selected editor's open project to a `.cclayproject` file. */
export async function saveToFile(command, out, force) {
	if (!String(out).endsWith(".cclayproject")) throw new LiveCliError("USAGE", "--out must end in .cclayproject");
	const described = await command("describe", {});
	const scenes = described?.document?.scenes;
	if (!Array.isArray(scenes) || scenes.length === 0) throw new LiveCliError("EDITOR_ERROR", "the live editor returned no scene document to save");
	const serializeSavedProject = await loadProjectSerializer();
	const text = serializeSavedProject({ ...described, name: described.name ?? described.sceneName });
	try {
		writeFileSync(out, text, { encoding: "utf8", flag: force ? "w" : "wx" });
	} catch (error) {
		if (error?.code === "EEXIST") throw new LiveCliError("FILE_EXISTS", `${out} exists; --force overwrites it`);
		throw error;
	}
	return { ok: true, path: out, bytes: Buffer.byteLength(text, "utf8") };
}
