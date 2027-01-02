// The agent works on one explicitly chosen module. The host never evaluates it.
import { createHash, randomUUID } from "node:crypto";
import { closeSync, lstatSync, mkdirSync, openSync, readFileSync, realpathSync, renameSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, extname, resolve } from "node:path";
import { replaceSource } from "./changes.mjs";
import { checkSyntax } from "./syntax.mjs";
import { removeEdits } from "./edits.mjs";
import { starter } from "./starter.mjs";

const MAX_BYTES = 4 * 1024 * 1024;
const digest = data => createHash("sha256").update(data).digest("hex");
function checkSize(size) {
	if (size > MAX_BYTES) throw new Error("Scene source exceeds 4 MiB. Keep large assets outside the module.");
}
function checkPath(file) {
	if (![".js", ".mjs"].includes(extname(file))) throw new Error("Choose a trusted local .js or .mjs scene file.");
}

export function initScene(file) {
	checkPath(file);
	mkdirSync(dirname(file), { recursive: true });
	writeFileSync(file, starter, { flag: "wx" });
	return readScene(file);
}

// Back to the starter, hand edits included. The rename leaves a connected preview no moment without a file.
export function resetScene(file) {
	checkPath(file);
	mkdirSync(dirname(file), { recursive: true });
	const temp = file + "." + randomUUID() + ".tmp";
	try {
		writeFileSync(temp, starter, { flag: "wx" });
		renameSync(temp, file);
	} finally { rmSync(temp, { force: true }); }
	removeEdits(file);
}

export function readScene(file) {
	checkPath(file);
	const stat = lstatSync(file, { throwIfNoEntry: false });
	if (!stat) throw Object.assign(new Error("No scene file at " + file + ". Create it with cclay scene init."), { code: "ENOENT" });
	if (!stat.isFile()) throw new Error("The selected scene must be a regular file, not a link.");
	checkSize(stat.size);
	const bytes = readFileSync(file);
	checkSize(bytes.length);
	return { scope: digest(realpathSync(resolve(file))), revision: digest(bytes),
		source: new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes) };
}

/** The scene, or the starter it begins with while no file is saved yet. Its first commit makes the file. */
export function openScene(file) {
	try { return readScene(file); }
	catch (error) {
		if (error.code !== "ENOENT") throw error;
		return { scope: digest(resolve(file)), revision: digest(starter), source: starter, unsaved: true };
	}
}

/** `finish` completes what was sent (imports.mjs). A refused version is kept as its author wrote it, not as finished. */
export async function commitScene(file, args, validate = checkSyntax, prepare, finish = source => source) {
	const before = openScene(file);
	const stale = () => new Error("Stale scene revision. Read the source again before applying this change.");
	if (args.revision !== before.revision) throw stale();
	if (args.retry !== undefined && !prepare) throw new Error("Retry requires the original MCP session.");
	const given = args.source ?? (prepare ? prepare(before, args).source : replaceSource(before.source, args.edits ?? [args]));
	if (typeof given !== "string" || !given.trim()) throw new Error("Expected non-empty JavaScript source.");
	const source = finish(given);
	checkSize(Buffer.byteLength(source));
	try { await validate(source); }
	catch (error) { throw prepare?.keep(before.revision, given, error) ?? error; }
	if (before.unsaved) initScene(file);
	if (source === before.source) return { revision: before.revision, changed: Boolean(before.unsaved), previous: before.source, given };

	const lock = file + ".cozyclay-lock", temp = file + "." + randomUUID() + ".tmp";
	// Serialize short commits from other agents. Check again after staging so a
	// human save during validation wins. Rename in the same directory.
	const fd = openSync(lock, "wx", 0o600);
	try {
		writeFileSync(temp, source, { flag: "wx", mode: lstatSync(file).mode & 0o777 });
		if (readScene(file).revision !== before.revision) throw stale();
		renameSync(temp, file);
	} finally {
		closeSync(fd);
		unlinkSync(lock);
		rmSync(temp, { force: true });
	}
	return { revision: digest(source), changed: true, previous: before.source, given };
}

