// Optional export folder. When the browser can pick a directory and the user
// chose one, exports are written there; any failure falls back to the
// ordinary browser download, so an export is never lost.
import { track } from "./analytics.js";

const DB_NAME = "cozyclay-export-workspace";
const DB_VERSION = 1;
const STORE_NAME = "handles";
const HANDLE_KEY = "folder";
const MAX_NAME_LENGTH = 180;
const MAX_ATTEMPTS = 10000;
const RESERVED_CHARS = "<>:\"/\\|?*";
const DOWNLOAD_SOURCE = /^(blob:|data:|https?:\/\/|\/)/i;

// Directory writes run one after another so two saves never pick the same free name.
let writeQueue = Promise.resolve();

function splitExtension(name) {
	const dot = name.lastIndexOf(".");
	if (dot <= 0) return { base: name, extension: "" };
	return { base: name.slice(0, dot), extension: name.slice(dot) };
}

/** A file name that is safe inside the chosen folder: one segment, no reserved characters. */
export function sanitizeExportName(name) {
	let safe = String(name ?? "");
	safe = safe.slice(Math.max(safe.lastIndexOf("/"), safe.lastIndexOf("\\")) + 1);
	safe = Array.from(safe, (char) => {
		const code = char.codePointAt(0);
		return code < 0x20 || code === 0x7f || RESERVED_CHARS.includes(char) ? "-" : char;
	}).join("");
	safe = safe.replace(/^[.\s]+/, "").replace(/[.\s]+$/, "").trim();
	if (!safe) return "cozyclay-export";
	if (safe.length > MAX_NAME_LENGTH) {
		const { base, extension } = splitExtension(safe);
		const keep = Math.max(1, MAX_NAME_LENGTH - extension.length);
		safe = base.slice(0, keep) + extension;
	}
	return safe;
}

/** Browser-download style numbering: "shot.zip", 2 -> "shot (2).zip". */
export function collisionName(name, index) {
	const { base, extension } = splitExtension(String(name));
	return `${base} (${index})${extension}`;
}

async function createFreeFile(directory, name) {
	const safe = sanitizeExportName(name);
	for (let index = 0; index < MAX_ATTEMPTS; index++) {
		const candidate = index === 0 ? safe : collisionName(safe, index);
		try {
			await directory.getFileHandle(candidate);
		} catch (error) {
			if (error?.name === "NotFoundError") {
				const handle = await directory.getFileHandle(candidate, { create: true });
				return { handle, name: candidate };
			}
			if (error?.name === "TypeMismatchError") continue;
			throw error;
		}
	}
	throw new Error("no free export file name");
}

async function writeBlobNow(directory, blob, name) {
	const target = await createFreeFile(directory, name);
	let writable = null;
	try {
		writable = await target.handle.createWritable();
		await writable.write(blob);
		await writable.close();
		return { name: target.name, bytes: blob.size };
	} catch (error) {
		try { await writable?.abort(); } catch { /* already closed */ }
		try { await directory.removeEntry(target.name); } catch { /* nothing to remove */ }
		throw error;
	}
}

/** Write a blob into the folder under a free name; never overwrites a file. */
export function writeBlobToDirectory(directory, blob, name) {
	const result = writeQueue.then(() => writeBlobNow(directory, blob, name));
	writeQueue = result.then(() => {}, () => {});
	return result;
}

function browserDownload(source, name) {
	if (typeof document === "undefined") throw new Error("browser download needs a document");
	if (typeof source === "string" && !DOWNLOAD_SOURCE.test(source)) throw new Error("unsupported export source");
	const anchor = document.createElement("a");
	let objectUrl = null;
	if (typeof source === "string") {
		anchor.href = source;
	} else {
		objectUrl = URL.createObjectURL(source);
		anchor.href = objectUrl;
	}
	anchor.download = sanitizeExportName(name);
	document.body.appendChild(anchor);
	anchor.click();
	anchor.remove();
	if (objectUrl) setTimeout(() => URL.revokeObjectURL(objectUrl), 10000);
}

async function toBlob(source) {
	if (source instanceof Blob) return source;
	if (typeof source === "string") {
		const response = await fetch(source);
		if (!response.ok) throw new Error(`export source could not be read (HTTP ${response.status})`);
		return response.blob();
	}
	throw new TypeError("an export must be a Blob or a URL");
}

function openDatabase() {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(DB_NAME, DB_VERSION);
		request.onupgradeneeded = () => {
			if (!request.result.objectStoreNames.contains(STORE_NAME)) request.result.createObjectStore(STORE_NAME);
		};
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
		request.onblocked = () => reject(new Error("export folder storage is blocked"));
	});
}

async function readStoredHandle() {
	let db = null;
	try {
		db = await openDatabase();
		return await new Promise((resolve, reject) => {
			const request = db.transaction(STORE_NAME, "readonly").objectStore(STORE_NAME).get(HANDLE_KEY);
			request.onsuccess = () => resolve(request.result ?? null);
			request.onerror = () => reject(request.error);
		});
	} catch {
		return null;
	} finally {
		db?.close();
	}
}

async function storeHandle(handle) {
	const db = await openDatabase();
	try {
		await new Promise((resolve, reject) => {
			const transaction = db.transaction(STORE_NAME, "readwrite");
			transaction.objectStore(STORE_NAME).put(handle, HANDLE_KEY);
			transaction.oncomplete = () => resolve();
			transaction.onerror = () => reject(transaction.error);
			transaction.onabort = () => reject(transaction.error);
		});
	} finally {
		db.close();
	}
}

async function checkPermission(handle) {
	if (!handle) return "denied";
	if (typeof handle.queryPermission !== "function") return "granted";
	try {
		return await handle.queryPermission({ mode: "readwrite" });
	} catch {
		return "denied";
	}
}

/** True when this browser can show a directory picker. */
export function canChooseExportWorkspace() {
	return typeof window !== "undefined" && typeof window.showDirectoryPicker === "function";
}

/** Let the user pick an export folder and remember it. */
export async function chooseExportWorkspace() {
	if (!canChooseExportWorkspace()) throw new Error("this browser cannot choose an export folder");
	const handle = await window.showDirectoryPicker({ id: "cozyclay-export-folder", mode: "readwrite" });
	await storeHandle(handle);
	return handle;
}

/** The remembered folder and its current permission, or null. Never rejects. */
export async function loadExportWorkspace() {
	try {
		const handle = await readStoredHandle();
		if (!handle) return null;
		return { handle, permission: await checkPermission(handle) };
	} catch {
		return null;
	}
}

/** Ask the browser for write access to the remembered folder. */
export async function requestExportWorkspacePermission(handle) {
	if (await checkPermission(handle) === "granted") return "granted";
	if (typeof handle?.requestPermission !== "function") return "granted";
	try {
		return await handle.requestPermission({ mode: "readwrite" });
	} catch {
		return "denied";
	}
}

/** Forget the remembered folder; exports go to the browser download again. */
export async function clearExportWorkspace() {
	let db = null;
	try {
		db = await openDatabase();
		await new Promise((resolve, reject) => {
			const transaction = db.transaction(STORE_NAME, "readwrite");
			transaction.objectStore(STORE_NAME).delete(HANDLE_KEY);
			transaction.oncomplete = () => resolve();
			transaction.onerror = () => reject(transaction.error);
			transaction.onabort = () => reject(transaction.error);
		});
		return true;
	} catch {
		return false;
	} finally {
		db?.close();
	}
}

// saveExport's fallback reasons as the closed export:saved vocabulary.
const SAVED_REASONS = { "unsupported": "unsupported", "no-workspace": "no_workspace", "workspace-permission": "permission", "workspace-write-failed": "write_failed" };

/** Save an export to the chosen folder, or hand it to the browser on any miss.
 * Every call reports export:saved (method and fallback reason, never a name). */
export async function saveExport(source, name, options = {}) {
	const result = await saveExportFile(source, name, options);
	(options.track ?? track)("export:saved", { method: result.method, reason: SAVED_REASONS[result.reason] ?? "none" });
	return result;
}

async function saveExportFile(source, name, options) {
	const download = options.download ?? browserDownload;
	const fallback = async (reason, error) => {
		await download(source, name);
		const result = { method: "download", name: sanitizeExportName(name), reason };
		if (error !== undefined) result.error = error;
		return result;
	};
	const injected = Object.prototype.hasOwnProperty.call(options, "directory");
	if (!injected && !canChooseExportWorkspace()) return fallback("unsupported");
	let directory;
	let permission;
	if (injected) {
		directory = options.directory;
		permission = options.permission ?? "granted";
	} else {
		const workspace = await loadExportWorkspace();
		directory = workspace?.handle ?? null;
		permission = workspace?.permission ?? "denied";
	}
	if (!directory) return fallback("no-workspace");
	if (permission !== "granted") return fallback("workspace-permission");
	try {
		const blob = await toBlob(source);
		const written = await writeBlobToDirectory(directory, blob, name);
		return { method: "workspace", name: written.name, bytes: written.bytes, folderName: directory.name ?? "Export folder" };
	} catch (error) {
		return fallback("workspace-write-failed", error);
	}
}
