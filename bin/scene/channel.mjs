import { randomUUID } from "node:crypto";
import { createWriteStream, mkdirSync, renameSync, rmSync, watch, watchFile, unwatchFile } from "node:fs";
import { basename, dirname, join } from "node:path";
import { pipeline } from "node:stream/promises";
import { readScene } from "./file.mjs";
import { compactSceneMessage } from "./protocol.mjs";

const EXPORT_TIMEOUT_MS = 15 * 60_000;
// The editor stops a change that builds for too long (src/scene-node/endless.js) and says how long that is. Its answer comes
// after, and on a slow computer the page has a drawing to end first. Giving up sooner would leave a scene that never ends in the file.
const MARGIN_MS = 7500, ANSWER_MS = 7500 + MARGIN_MS, LONGEST_ANSWER_MS = 40_000 + MARGIN_MS;
const ACTIONS = ["present", "status", "capture", "measure", "control", "export"];

function json(res, status, value) {
	res.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
	res.end(JSON.stringify(value));
}

async function body(req, limit) {
	const parts = [];
	let bytes = 0;
	for await (const part of req) {
		if ((bytes += part.length) > limit) throw new Error("Request too large");
		parts.push(part);
	}
	return JSON.parse(Buffer.concat(parts).toString("utf8"));
}

const send = (client, data) => client.write("data: " + JSON.stringify(data) + "\n\n");

// The HTTP surface reports editor state, samples a shot, runs the editor's own
// undoable controls and takes the video it exports. Code changes are local
// filesystem operations outside the browser. No HTTP eval API.
export function sceneChannel(file) {
	let patience = ANSWER_MS;
	const clients = new Set(), pending = new Map(), heartbeats = new Set(), sentRevisions = new WeakMap();
	const sendRevision = (client, revision) => {
		if (sentRevisions.get(client) === revision) return;
		sentRevisions.set(client, revision);
		send(client, { revision });
	};
	let watcher, timer;
	function changed() {
		try {
			const { revision } = readScene(file);
			// Each client deduplicates its own revision. A fast edit and rollback
			// can otherwise leave a queried client on the intermediate version.
			for (const client of clients) sendRevision(client, revision);
		} catch (error) {
			for (const client of clients) send(client, { error: error.message });
		}
	}
	function start() {
		// Editors usually rename a temporary file into place. Watching the
		// directory survives that rename on macOS, Windows and Linux.
		try {
			watcher = watch(dirname(file), { persistent: false }, (_, name) => {
				if (name && name !== basename(file)) return;
				clearTimeout(timer);
				timer = setTimeout(changed, 12);
			});
			watcher.on("error", () => watcher?.close());
		} catch { /* Polling also covers network mounts without native events. */ }
		watchFile(file, { interval: watcher ? 1000 : 250, persistent: false }, changed);
	}
	function stop() {
		unwatchFile(file, changed);
		clearTimeout(timer);
		watcher?.close();
		watcher = null;
	}
	function subscribe(req, res) {
		res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store", "X-Accel-Buffering": "no" });
		if (!clients.size) start();
		clients.add(res);
		const heartbeat = setInterval(() => res.write(": live\n\n"), 20000);
		heartbeats.add(heartbeat);
		res.once("close", () => {
			clearInterval(heartbeat);
			heartbeats.delete(heartbeat);
			clients.delete(res);
			if (!clients.size) stop();
			for (const entry of pending.values()) if (entry.client === res) entry.finish(409, { error: "Editor disconnected." });
		});
		// Catch renames between serving the document and the first subscription.
		try { sendRevision(res, readScene(file).revision); }
		catch (error) { send(res, { error: error.message }); }
	}
	function inquire(res, query) {
		if (!ACTIONS.includes(query?.action)) return json(res, 400, { error: "Unknown scene query." });
		const disk = readScene(file);
		if (query.scope !== disk.scope) return json(res, 409, { error: "This preview serves a different file. Check --file and --port." });
		if (query.revision !== disk.revision) return json(res, 409, { sameScene: true, error: "The scene file changed. Read the source again." });
		const client = Array.from(clients).at(-1);
		// Whether this server shows the scene is known here, without the editor.
		if (query.action === "present") return json(res, 200, { connected: Boolean(client), revision: disk.revision });
		if (!client) return json(res, 200, { connected: false, revision: disk.revision });
		if (pending.size >= 16) return json(res, 429, { sameScene: true, error: "Editor busy." });
		const id = randomUUID();
		function finish(status, result) {
			clearTimeout(timer);
			pending.delete(id);
			if (!res.destroyed) json(res, status, result);
		}
		const timer = setTimeout(() => finish(408, { sameScene: true, error: "The editor did not respond in time." }), query.action === "export" ? EXPORT_TIMEOUT_MS : patience);
		pending.set(id, { client, finish, action: query.action });
		send(client, compactSceneMessage({ id, ...query, revision: disk.revision }));
	}
	// The editor sends the video it exported for a pending request. It lands in "exports" beside the module.
	async function receive(req, res, id) {
		const entry = pending.get(id);
		if (entry?.action !== "export" || req.method !== "POST" || req.headers["content-type"] !== "video/mp4") return json(res, 404, {});
		const folder = join(dirname(file), "exports"), video = join(folder, id + ".mp4"), temp = video + ".tmp";
		try {
			mkdirSync(folder, { recursive: true });
			await pipeline(req, createWriteStream(temp, { flags: "wx" }));
			renameSync(temp, video);
			entry.file = video;
			json(res, 200, {});
		} catch (error) {
			rmSync(temp, { force: true });
			json(res, 400, { error: error.message });
		}
	}
	const handler = async (req, res, path) => {
		const { origin, host } = req.headers;
		const browser = origin === "http://" + host && req.headers["sec-fetch-site"] !== "cross-site";
		if (path === "/scene/events" && req.method === "GET" &&
			(browser || (!origin && req.headers["sec-fetch-site"] === "same-origin"))) return subscribe(req, res);
		if (path === "/scene/export" && browser) return receive(req, res, new URL(req.url, origin).searchParams.get("id"));
		if (req.method !== "POST" || req.headers["content-type"] !== "application/json") return json(res, 405, {});
		try {
			if (path === "/scene/query" && !origin && !req.headers["sec-fetch-site"]) return inquire(res, await body(req, 16384));
			if (path === "/scene/reply" && browser) {
				const data = await body(req, 6 * 1024 * 1024);
				const entry = pending.get(data.id);
				if (data.allowance > 0) patience = Math.min(LONGEST_ANSWER_MS, Math.max(ANSWER_MS, data.allowance + MARGIN_MS));
				if (!entry) return json(res, 404, {});
				entry.finish(200, { ...data.result, ...(entry.file ? { file: entry.file } : {}), connected: true });
				return json(res, 200, {});
			}
			json(res, 403, {});
		} catch (error) { json(res, 400, { error: error.message }); }
	};
	// Asks the open editor to put its pending hand edits in the scene's folder. No editor means nothing is pending.
	handler.save = () => new Promise(resolve => {
		const client = Array.from(clients).at(-1);
		if (!client) return resolve({ saved: true });
		const id = randomUUID();
		function finish(status, result) {
			clearTimeout(timer);
			pending.delete(id);
			resolve(result);
		}
		const timer = setTimeout(() => finish(408, { error: "The editor did not save in time." }), 3000);
		pending.set(id, { client, finish });
		send(client, { id, action: "save" });
	});
	handler.close = () => {
		stop();
		for (const hb of heartbeats) clearInterval(hb);
		heartbeats.clear();
		for (const entry of [...pending.values()]) entry.finish(409, { error: "Scene switched." });
		for (const client of [...clients]) { try { client.end(); } catch { /* closing */ } }
		clients.clear();
	};
	return handler;
}
