/** Read a 3D model from a path the agent wrote, so the agent never handles file contents. */
import { constants } from "node:fs";
import { open } from "node:fs/promises";
import { homedir } from "node:os";
import { basename, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { classifyMeshBytes, meshMimeForKind } from "../src/mesh-sniff.js";
import { ASSET_MAX_SOURCE_BYTES } from "../src/scene-assets.js";

const LIMIT_MB = Math.round(ASSET_MAX_SOURCE_BYTES / (1024 * 1024));
// Zero where the platform cannot refuse links at open time.
const NO_FOLLOW = constants.O_NOFOLLOW ?? 0;

function fileUrlToPath(text) {
	let url;
	try {
		url = new URL(text);
	} catch {
		return text.replace(/^file:\/\//i, "");
	}
	if (process.platform === "win32") return fileURLToPath(url);
	return decodeURIComponent(url.pathname);
}

export function normalizeMeshPath(raw, { home = homedir() } = {}) {
	const text = typeof raw === "string" ? raw.trim() : "";
	if (!text) throw new Error("A file path is required.");
	if (/^file:/i.test(text)) return resolve(fileUrlToPath(text));
	if (text === "~") return home;
	if (text.startsWith("~/")) return resolve(home, text.slice(2));
	return resolve(text);
}

const directoryError = () => new Error("That path is a directory, not a 3D model.");

export async function readMeshFromPath(raw) {
	const path = normalizeMeshPath(raw);
	let handle;
	try {
		handle = await open(path, constants.O_RDONLY | NO_FOLLOW);
	} catch (error) {
		if (error?.code === "EISDIR") throw directoryError();
		throw new Error(`Could not read that file: ${error?.message ?? String(error)}`, { cause: error });
	}
	try {
		const stats = await handle.stat();
		if (stats.isDirectory()) throw directoryError();
		// Checked before reading so an oversize file is never loaded.
		if (stats.size > ASSET_MAX_SOURCE_BYTES) {
			throw new Error(`That model is too large to import — larger than ${LIMIT_MB} MB.`);
		}
		const bytes = await handle.readFile();
		const kind = classifyMeshBytes(bytes);
		if (kind === "fbx-old") throw new Error("That FBX file is too old to import.");
		const mimeType = meshMimeForKind(kind);
		if (!mimeType) throw new Error("That file is not a 3D model.");
		return { path, name: basename(path), bytes, kind, mimeType };
	} finally {
		try {
			await handle.close();
		} catch {
			// A close failure must not hide the read result or its error.
		}
	}
}
