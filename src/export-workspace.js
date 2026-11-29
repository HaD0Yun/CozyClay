import { track as defaultTrack } from "./analytics.js";

// Exports go into a folder the user picked once (File System Access API), and
// fall back to an ordinary browser download on any miss, so no export is lost.
// Nothing here touches browser globals at load time: the node test imports it.

const FALLBACK_NAME = "cozyclay-export";
const MAX_NAME_LENGTH = 180;
const MAX_CANDIDATES = 10000;
const PICKER_ID = "cozyclay-export-folder";
const DOWNLOAD_URL_LIFETIME_MS = 10000;

// Folders users already picked stay remembered only while these stay the same.
const DB_NAME = "cozyclay-export-workspace";
const DB_VERSION = 1;
const STORE_NAME = "handles";
const FOLDER_KEY = "folder";

// The analytics values are a closed set (src/analytics-values.js), so the
// result's descriptive reasons are mapped instead of sent as they are.
const TRACKED_REASONS = {
	unsupported: "unsupported",
	"no-workspace": "no_workspace",
	"workspace-permission": "permission",
	"workspace-write-failed": "write_failed",
};

const RESERVED_CHARACTERS = new Set('<>:"/\\|?*');
const isUnsafe = (character) => {
	const code = character.charCodeAt(0);
	return code < 0x20 || code === 0x7f || RESERVED_CHARACTERS.has(character);
};
const DOWNLOADABLE_SOURCE = /^(blob:|data:|https?:\/\/|\/)/i;

function splitExtension(name) {
	const dot = name.lastIndexOf(".");
	if (dot <= 0) return { stem: name, extension: "" };
	return { stem: name.slice(0, dot), extension: name.slice(dot) };
}

export function sanitizeExportName(name) {
	const text = name == null ? "" : String(name);
	const segment = text.slice(Math.max(text.lastIndexOf("/"), text.lastIndexOf("\\")) + 1);
	const cleaned = Array.from(segment, (character) => (isUnsafe(character) ? "-" : character))
		.join("")
		.replace(/^[.\s]+/, "")
		.replace(/[.\s]+$/, "");
	if (!cleaned) return FALLBACK_NAME;
	if (cleaned.length <= MAX_NAME_LENGTH) return cleaned;
	const { stem, extension } = splitExtension(cleaned);
	const room = Math.max(1, MAX_NAME_LENGTH - extension.length);
	return stem.slice(0, room) + extension;
}

export function collisionName(name, index) {
	const { stem, extension } = splitExtension(String(name));
	return `${stem} (${index})${extension}`;
}

// A lookup that fails with NotFoundError is the only proof a name is free.
async function isFree(directory, candidate) {
	try {
		await directory.getFileHandle(candidate);
		return false;
	} catch (error) {
		if (error?.name === "NotFoundError") return true;
		if (error?.name === "TypeMismatchError") return false;
		throw error;
	}
}

async function findFreeName(directory, name) {
	for (let index = 0; index < MAX_CANDIDATES; index += 1) {
		const candidate = index === 0 ? name : collisionName(name, index);
		if (await isFree(directory, candidate)) return candidate;
	}
	throw new Error("no free export file name");
}

async function writeNow(directory, blob, requestedName) {
	const name = await findFreeName(directory, sanitizeExportName(requestedName));
	const fileHandle = await directory.getFileHandle(name, { create: true });
	let writer = null;
	try {
		writer = await fileHandle.createWritable();
		await writer.write(blob);
		await writer.close();
	} catch (error) {
		// A half-written file would look like a finished export, so it goes.
		try { await writer?.abort(); } catch { /* already broken */ }
		try { await directory.removeEntry(name); } catch { /* nothing left to clean */ }
		throw error;
	}
	return { name, bytes: blob.size };
}

// One queue for the whole page: picking a free name and creating it must not
// interleave, or two overlapping saves could claim the same name.
let writeQueue = Promise.resolve();

export function writeBlobToDirectory(directory, blob, name) {
	const result = writeQueue.then(() => writeNow(directory, blob, name));
	writeQueue = result.catch(() => {});
	return result;
}

export function canChooseExportWorkspace() {
	return typeof window !== "undefined" && typeof window.showDirectoryPicker === "function";
}

function openDatabase() {
	return new Promise((resolve, reject) => {
		if (typeof indexedDB === "undefined") {
			reject(new Error("IndexedDB is not available"));
			return;
		}
		const request = indexedDB.open(DB_NAME, DB_VERSION);
		request.onupgradeneeded = () => {
			const db = request.result;
			if (!db.objectStoreNames.contains(STORE_NAME)) db.createObjectStore(STORE_NAME);
		};
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
		request.onblocked = () => reject(new Error("export folder storage is blocked"));
	});
}

// Runs one request against the handle store and closes the connection after.
async function withHandleStore(mode, makeRequest) {
	const db = await openDatabase();
	try {
		return await new Promise((resolve, reject) => {
			const transaction = db.transaction(STORE_NAME, mode);
			const request = makeRequest(transaction.objectStore(STORE_NAME));
			let value;
			request.onsuccess = () => { value = request.result; };
			transaction.oncomplete = () => resolve(value);
			transaction.onerror = () => reject(transaction.error || request.error);
			transaction.onabort = () => reject(transaction.error || new Error("export folder storage aborted"));
		});
	} finally {
		db.close();
	}
}

export async function chooseExportWorkspace() {
	if (!canChooseExportWorkspace()) throw new Error("This browser cannot choose an export folder");
	const handle = await window.showDirectoryPicker({ id: PICKER_ID, mode: "readwrite" });
	await withHandleStore("readwrite", (store) => store.put(handle, FOLDER_KEY));
	return handle;
}

async function checkPermission(handle) {
	if (typeof handle?.queryPermission !== "function") return "granted";
	try {
		return await handle.queryPermission({ mode: "readwrite" });
	} catch {
		return "denied";
	}
}

export async function loadExportWorkspace() {
	try {
		const handle = await withHandleStore("readonly", (store) => store.get(FOLDER_KEY));
		if (!handle) return null;
		return { handle, permission: await checkPermission(handle) };
	} catch {
		return null;
	}
}

export async function requestExportWorkspacePermission(handle) {
	if (await checkPermission(handle) === "granted") return "granted";
	if (typeof handle?.requestPermission !== "function") return "granted";
	try {
		return await handle.requestPermission({ mode: "readwrite" });
	} catch {
		return "denied";
	}
}

export async function clearExportWorkspace() {
	try {
		await withHandleStore("readwrite", (store) => store.delete(FOLDER_KEY));
		return true;
	} catch {
		return false;
	}
}

async function readSource(source) {
	if (typeof Blob !== "undefined" && source instanceof Blob) return source;
	if (typeof source !== "string") throw new TypeError("An export source must be a Blob or a URL");
	const response = await fetch(source);
	if (!response.ok) throw new Error(`Export source answered HTTP ${response.status}`);
	return response.blob();
}

function browserDownload(source, name) {
	if (typeof document === "undefined") throw new Error("No document to download into");
	let href = source;
	let madeUrl = false;
	if (typeof source === "string") {
		if (!DOWNLOADABLE_SOURCE.test(source)) throw new Error("unsupported export source");
	} else {
		href = URL.createObjectURL(source);
		madeUrl = true;
	}
	const anchor = document.createElement("a");
	anchor.href = href;
	anchor.download = sanitizeExportName(name);
	anchor.style.display = "none";
	document.body.appendChild(anchor);
	try {
		anchor.click();
	} finally {
		anchor.remove();
	}
	// The browser reads the URL after the click returns, so it is kept a while.
	if (madeUrl) setTimeout(() => URL.revokeObjectURL(href), DOWNLOAD_URL_LIFETIME_MS);
}

// Decides where the save goes; a null directory means a download with reason.
async function resolveTarget(options) {
	if ("directory" in options) {
		if (!options.directory) return { reason: "no-workspace" };
		return { directory: options.directory, permission: options.permission ?? "granted" };
	}
	if (!canChooseExportWorkspace()) return { reason: "unsupported" };
	const remembered = await loadExportWorkspace();
	if (!remembered) return { reason: "no-workspace" };
	return { directory: remembered.handle, permission: remembered.permission };
}

async function saveOnce(source, name, options) {
	const download = options.download || browserDownload;
	const target = await resolveTarget(options);
	let fallback = target.reason ? { reason: target.reason } : null;
	if (!fallback && target.permission !== "granted") fallback = { reason: "workspace-permission" };
	if (!fallback) {
		try {
			const blob = await readSource(source);
			const written = await writeBlobToDirectory(target.directory, blob, name);
			return { method: "workspace", name: written.name, bytes: written.bytes, folderName: target.directory.name || "Export folder" };
		} catch (error) {
			fallback = { reason: "workspace-write-failed", error };
		}
	}
	await download(source, name);
	return { method: "download", name: sanitizeExportName(name), ...fallback };
}

export async function saveExport(source, name, options = {}) {
	const result = await saveOnce(source, name, options);
	const report = options.track || defaultTrack;
	// Only the closed method and reason leave the page, never the file name.
	try {
		report("export:saved", { method: result.method, reason: result.method === "workspace" ? "none" : TRACKED_REASONS[result.reason] });
	} catch { /* analytics must never fail a save */ }
	return result;
}
