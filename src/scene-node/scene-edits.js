// The hand edits of a scene a host named by id. The server keeps them in the scene's folder (bin/scene/edits.mjs);
// this is the same getItem/setItem the editor uses for browser storage, read once at start and written through.
const VERSION = 1;
// Browsers refuse a keepalive request above 64 KiB, so a larger save goes without it.
const KEEPALIVE_LIMIT = 60 * 1024;

// Before scenes had an id, their edits sat in this browser under a hash of the module's path.
function browserEntries(scope, storage = globalThis.localStorage) {
	const prefix = "cozyclay." + scope + ".", found = [];
	try {
		for (let i = 0; i < storage.length; i++) {
			const name = storage.key(i);
			if (name.startsWith(prefix)) found.push([name.slice(prefix.length), storage.getItem(name)]);
		}
	} catch { /* Denied storage has nothing to bring over. */ }
	return found;
}

export async function openSceneEdits(id, oldScope, onError) {
	const url = "/scene/edits?scene=" + encodeURIComponent(id);
	const response = await fetch(url);
	if (!response.ok) throw new Error("Cannot read the scene's saved edits (" + response.status + ")");
	const { status, entries } = await response.json();
	const values = new Map(Object.entries(entries));
	const readOnly = status === "future";
	let dirty = false, saving = null;

	async function write() {
		while (dirty) {
			dirty = false;
			const body = JSON.stringify({ version: VERSION, entries: Object.fromEntries(values) });
			try {
				const send = keepalive => fetch(url, { method: "PUT", headers: { "Content-Type": "application/json" }, body, keepalive });
				// The browser's keepalive budget is shared with requests that just ended: a refused one goes without it.
				const saved = await (new Blob([body]).size < KEEPALIVE_LIMIT ? send(true).catch(() => send(false)) : send(false));
				if (!saved.ok) throw Object.assign(new Error((await saved.json()).error), { gone: [404, 410].includes(saved.status) });
			} catch (error) {
				// Keep the change for the next save instead of retrying in a loop.
				dirty = true;
				throw error;
			}
		}
	}
	function flush() {
		if (readOnly) return Promise.resolve();
		saving ??= write().finally(() => { saving = null; });
		return saving;
	}
	const save = () => { flush().catch(onError); };

	if (status === "absent") {
		for (const [name, value] of browserEntries(oldScope)) values.set(name, value);
		if (values.size) { dirty = true; save(); }
	}
	return {
		readOnly, flush,
		getItem: name => values.get(name) ?? null,
		setItem(name, value) {
			if (values.get(name) === value) return;
			values.set(name, value);
			dirty = true;
			save();
		},
	};
}
