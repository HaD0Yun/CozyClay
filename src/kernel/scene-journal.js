import { kernelResult } from "./kernel-wasm.js";

export const JOURNAL_KEY_PREFIX = "cozyclay.kernel.v1:";
/** Journal text kept in the browser's storage, characters, for all scenes together. */
export const JOURNAL_LIMIT = 2_000_000;
/** What a browser gives one site's storage, characters; the journals take at most what twice the page's own keys leave of it. */
export const STORAGE_ROOM = 5_000_000;

// ---- the journals this browser keeps: one key per scene, { lines, at } ----
const readLines = (storage, key) => {
	try { const value = JSON.parse(storage?.getItem(JOURNAL_KEY_PREFIX + key) ?? "null"); return Array.isArray(value?.lines) ? value.lines : []; }
	catch { return []; }
};
const keysOf = storage => { try { return Array.from({ length: storage?.length ?? 0 }, (_, i) => storage.key(i)).filter(name => typeof name === "string"); } catch { return []; } };
const sizeOf = (storage, name) => { try { return name.length + (storage.getItem(name)?.length ?? 0); } catch { return 0; } };
/**
 * How many characters the journals may take now: JOURNAL_LIMIT, and no more than what twice the page's own keys
 * (its scenes, its session) leave of STORAGE_ROOM, so the page's own save never finds the room taken by a journal.
 */
export function journalRoom(storage) {
	const own = keysOf(storage).filter(name => !name.startsWith(JOURNAL_KEY_PREFIX)).reduce((n, name) => n + sizeOf(storage, name), 0);
	return Math.max(0, Math.min(JOURNAL_LIMIT, STORAGE_ROOM - 2 * own));
}
/** Writes scene `key`'s journal. Other scenes' journals go, oldest first, until all fit `room`; false when this one alone does not fit or the storage refuses it. */
function writeLines(storage, key, lines, room) {
	const text = JSON.stringify({ lines, at: Date.now() }), mine = JOURNAL_KEY_PREFIX + key;
	if (mine.length + text.length > room) return false;
	const others = keysOf(storage).filter(name => name.startsWith(JOURNAL_KEY_PREFIX) && name !== mine).map(name => {
		let at = 0;
		try { at = JSON.parse(storage.getItem(name))?.at ?? 0; } catch { /* not a journal this build wrote: the first to go */ }
		return { name, at, size: sizeOf(storage, name) };
	}).sort((a, b) => a.at - b.at);
	let total = others.reduce((n, row) => n + row.size, 0) + mine.length + text.length;
	try {
		while (total > room && others.length) { const gone = others.shift(); storage.removeItem(gone.name); total -= gone.size; }
		storage?.setItem(mine, text);
		return true;
	} catch { return false; }
}
const dropLines = (storage, key) => { try { storage?.removeItem?.(JOURNAL_KEY_PREFIX + key); } catch { /* nothing kept */ } };

export function sceneJournal({ call, session, storage, kernel, documentNow, owner }) {
	let key = null, lines = [];
	// ---- the journal this page keeps (owner mode) ----
	// The live session's history lasts until the page is closed: what the browser's storage has room for never cuts
	// it short. The storage keeps a copy for a reload: the whole journal when it fits; else the document as it is now,
	// as a journal that starts there (a reload continues from the same document, with no steps back past it); else
	// none (`kept`). `lines` is the live session's whole journal while it may still be kept whole (adopt opens the
	// session again on it); once it passed the room it is let go (null), as it only grows: the kernel holds the history.
	let linesChars = 0, kept = "none";
	function keepJournal() {
		if (!owner()) return;
		const fresh = call("journal").lines;
		if (!fresh.length) return;
		lines?.push(...fresh);
		for (const line of fresh) linesChars += line.length;
		keepLines();
	}
	function keepLines(current = documentNow()) {
		const room = journalRoom(storage);
		// a line's JSON text is its characters, two quotes and a comma, and a few more for each escaped character
		if (lines && linesChars + 3 * lines.length <= room && writeLines(storage, key, lines, room)) { kept = "whole"; return; }
		lines = null;
		const start = startLines(room, current);
		if (start && writeLines(storage, key, start, room)) { kept = "now"; return; }
		dropLines(storage, key);
		kept = "none";
	}
	/** The journal of a history that starts at the live session's document now (null: it does not fit `room`), made on a side session so the live one keeps its history. */
	function startLines(room, current) {
		if (!current || room <= 0 || JSON.stringify(current).length > room) return null;
		const side = `${session}~kept`, as = (method, params = {}) => kernelResult(kernel().call({ method, session: side, params }));
		try {
			as("open", { document: call("doc").document, pageJournal: true, lines: [] });
			return as("journal").lines;
		} catch { return null; }
		finally { try { as("close"); } catch { /* not opened */ } }
	}
	/** The live session's journal is `next` (a session opened again on it, or a new one). */
	function startJournal(next) {
		lines = next;
		linesChars = next.reduce((n, line) => n + line.length, 0);
	}

	function open(document, sceneKey, journalLines) {
		key = sceneKey;
		startJournal(journalLines ?? readLines(storage, key));
		let opened;
		try { opened = call("open", { document, pageJournal: true, lines }); }
		catch (error) {
			// a journal this build cannot continue: start again from the page's document
			console.warn("scene kernel: the kept history did not open; it starts again from the page", error);
			startJournal([]);
			opened = call("open", { document, pageJournal: true, lines });
		}
		if (opened.continued === false) startJournal([]);
		return opened;
	}

	/** Add an entire document as a commit when a patch cannot express the change. */
	function adopt(document, revision) {
		keepJournal();
		const branch = call("tx", { action: "list" }).branch;
		call("close");
		// a journal let go (it passed the storage's room): the history starts again at the page's document
		if (!lines) {
			const opened = call("open", { document, pageJournal: true, lines: [] });
			startJournal([]); keepJournal();
			return opened;
		}
		const n = lines.reduce((most, line) => { try { return Math.max(most, JSON.parse(line).n ?? 0); } catch { return most; } }, 0) + 1;
		const line = JSON.stringify({ n, kind: "commit", label: "page", revision: revision + 1, branch, document });
		try {
			const opened = call("open", { document, pageJournal: true, lines: [...lines, line] });
			startJournal([...lines, line]);
			keepLines(document);
			return opened;
		} catch (error) {
			console.warn("scene kernel: the page's document did not go in whole", error);
			call("open", { document, pageJournal: true, lines });
			return false;
		}

	}
	return { open, adopt, keepJournal, lines: () => [...(lines ?? [])], chars: () => linesChars, kept: () => kept };
}
