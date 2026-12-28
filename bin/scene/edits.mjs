// What a person changed by hand in the editor, kept in the scene's own folder next to its module. A host names the
// scene by an id of its own, so the edits follow the folder when a project is renamed or moved.
import { randomUUID } from "node:crypto";
import { readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const VERSION = 1;
export const MAX_EDITS_BYTES = 32 * 1024 * 1024;

// A scene folder holds content.js and its edits.json. Another file name may have scenes beside it, so it is in the name.
const editsFile = (sceneFile) => join(dirname(sceneFile), basename(sceneFile) === "content.js" ? "edits.json" : basename(sceneFile) + ".edits.json");

function parseEntries(text) {
	const value = JSON.parse(text);
	if (value?.version > VERSION) return { status: "future" };
	const entries = value?.version === VERSION ? value.entries : null;
	if (!entries || typeof entries !== "object" || Array.isArray(entries) ||
		!Object.values(entries).every(entry => typeof entry === "string")) throw new TypeError("Invalid scene edits.");
	return { status: "valid", entries };
}

// "absent" lets the page bring over edits an earlier version kept in the browser. A damaged file is set aside, never
// overwritten, and a file from a newer version is left alone.
export function readEdits(sceneFile) {
	const file = editsFile(sceneFile);
	let text;
	try { text = readFileSync(file, "utf8"); }
	catch (error) {
		if (error.code === "ENOENT") return { status: "absent", entries: {} };
		throw error;
	}
	try { return { entries: {}, ...parseEntries(text) }; }
	catch {
		renameSync(file, file + ".damaged-" + Date.now());
		return { status: "damaged", entries: {} };
	}
}

export const removeEdits = (sceneFile) => rmSync(editsFile(sceneFile), { force: true });

// A page sends the entries it changed. The others stay as they are: two pages may show one scene.
// The folder must exist: a scene deleted outside the app must not come back as a folder that holds only edits.
export function writeEdits(sceneFile, text) {
	const given = parseEntries(text);
	if (given.status !== "valid") throw new TypeError("Invalid scene edits.");
	const kept = readEdits(sceneFile);
	if (kept.status === "future") throw new Error("These edits were saved by a newer CozyClay.");
	const file = editsFile(sceneFile), temp = file + "." + randomUUID() + ".tmp";
	try {
		writeFileSync(temp, JSON.stringify({ version: VERSION, entries: { ...kept.entries, ...given.entries } }), { flag: "wx" });
		renameSync(temp, file);
	} finally { rmSync(temp, { force: true }); }
}
