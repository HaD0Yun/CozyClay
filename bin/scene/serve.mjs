import { createServer } from "node:http";
import { createHash, randomUUID } from "node:crypto";
import { createReadStream, readFileSync, statSync } from "node:fs";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createHostGate, takeHostSecret } from "../host-secret.mjs";
import { createTelemetryRelay } from "../telemetry-relay.mjs";
import { readScene, resetScene } from "./file.mjs";
import { sceneChannel } from "./channel.mjs";
import { MAX_EDITS_BYTES, readEdits, writeEdits } from "./edits.mjs";

const dist = fileURLToPath(new URL("../../dist/scene-node/", import.meta.url));
const types = { ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
	".woff2": "font/woff2", ".txt": "text/plain", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".png": "image/png", ".webp": "image/webp" };
const HOST = "127.0.0.1";
// The page's own import map is the one inline script it may have.
const policyFor = html => "default-src 'self'; script-src 'self'" + [...html.matchAll(/<script type="importmap">([^]*?)<\/script>/g)]
	.map(([, map]) => " 'sha256-" + createHash("sha256").update(map).digest("base64") + "'").join("") + " 'wasm-unsafe-eval' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; worker-src 'self' blob:; connect-src 'self' blob: data:; frame-ancestors 'self'; base-uri 'none'; object-src 'none'";

async function readBody(req, limit) {
	const chunks = [];
	let bytes = 0;
	for await (const part of req) {
		if ((bytes += part.length) > limit) throw new Error("Request too large.");
		chunks.push(part);
	}
	return Buffer.concat(chunks).toString("utf8");
}

function replyJson(res, status, data) {
	res.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
	res.end(JSON.stringify(data));
}

const attribute = value => value.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");

// The scenes that come with CozyClay are nobody's own: hand edits of them stay in the browser, not in the package.
const bundledScene = resolve(dist, "scene/content.js"), exampleScene = fileURLToPath(new URL("../../scene/content.js", import.meta.url));
const ownScene = file => ![bundledScene, exampleScene].includes(resolve(file));

// Vite and the installed launcher must serve the exact bytes whose hash the
// editor requested. A rename between the HTML and module requests yields 409.
export function scenePreview(file, defaultScene = false, sceneId = null, counted = false) {
	const channel = sceneChannel(file);
	return {
		close() { channel.close(); },
		save: () => channel.save(),
		inject(html) {
			const { revision, scope } = readScene(file);
			const storageKey = file === bundledScene ? "bundled" : file === exampleScene ? "" : scope;
			return html.replace("</head>",
				'<meta name="cozyclay-scene" content="' + revision + '" data-scope="' + storageKey + '"' +
				(sceneId ? ' data-scene="' + attribute(sceneId) + '"' : '') +
				(defaultScene ? ' data-default' : '') + (counted ? ' data-counted' : '') + '></head>');
		},
		handle(req, res, path) {
			// A page of the scene before this one asks again when its channel ends. It must not take this scene for its own:
			// 204 tells its EventSource to stop.
			if (path === "/scene/events" && (new URL(req.url, "http://127.0.0.1").searchParams.get("scene") ?? sceneId ?? "") !== (sceneId ?? "")) {
				res.writeHead(204).end();
				return true;
			}
			if (["/scene/events", "/scene/query", "/scene/reply", "/scene/export"].includes(path)) {
				void channel(req, res, path);
				return true;
			}
			if (path !== "/scene/content.js") return false;
			if (!["GET", "HEAD"].includes(req.method)) {
				res.writeHead(405).end();
				return true;
			}
			try {
				const { revision, source } = readScene(file);
				const expected = new URL(req.url, "http://127.0.0.1").searchParams.get("revision");
				if (expected && expected !== revision) res.writeHead(409).end();
				else res.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store",
					"Content-Length": Buffer.byteLength(source) }).end(req.method === "HEAD" ? undefined : source);
			} catch { res.writeHead(503).end(); }
			return true;
		},
	};
}

export function serveScene({ port, file, sceneId = null, defaultScene, hostSecret = takeHostSecret(), routes, onOpen, telemetry }) {
	const relay = telemetry && createTelemetryRelay(telemetry);
	const allow = createHostGate(hostSecret);
	const index = resolve(dist, "scene/index.html");
	if (!statSync(index, { throwIfNoEntry: false })?.isFile()) throw new Error("Scene editor not built. Run npm run build:scene first.");
	readScene(file);
	const policy = policyFor(readFileSync(index, "utf8"));
	// Where each scene a host named is now, by the key its page saves with. A page that is going away still saves to
	// its own scene, also after the host moved that scene's folder. A scene that starts over gets a new key, so the
	// old page's last save finds no scene instead of bringing the old edits back.
	const scenes = new Map(), keys = new Map();
	function keyFor(id, at, fresh = false) {
		if (!id) return null;
		if (fresh) scenes.delete(keys.get(id));
		if (fresh || !keys.has(id)) keys.set(id, randomUUID());
		scenes.set(keys.get(id), at);
		return keys.get(id);
	}
	const idOf = (id, at) => id || (ownScene(at) ? at : null);
	let preview = scenePreview(file, defaultScene, keyFor(idOf(sceneId, file), file), !!relay);
	const handleEdits = async (req, res) => {
		const { origin, host } = req.headers;
		if (req.headers["sec-fetch-site"] === "cross-site" || (origin && origin !== "http://" + host)) return replyJson(res, 403, { error: "Forbidden origin." });
		const at = scenes.get(new URL(req.url, "http://127.0.0.1").searchParams.get("scene"));
		if (!at) return replyJson(res, 404, { error: "Unknown scene." });
		try {
			if (req.method === "GET") return replyJson(res, 200, readEdits(at));
			if (req.method !== "PUT" || req.headers["content-type"] !== "application/json") return replyJson(res, 405, { error: "Method not allowed." });
			writeEdits(at, await readBody(req, MAX_EDITS_BYTES));
			replyJson(res, 200, { saved: true });
		} catch (error) {
			if (error.code === "ENOENT") replyJson(res, 410, { error: "The scene's folder is gone." });
			else replyJson(res, 400, { error: error.message });
		}
	};
	const handleSwitch = async (req, res) => {
		const reply = (status, data) => replyJson(res, status, data);
		if (req.method !== "POST") return reply(405, { error: "Method not allowed." });
		if (req.headers.origin || req.headers["sec-fetch-site"]) return reply(403, { error: "Forbidden origin." });
		try {
			const parsed = JSON.parse(await readBody(req, 8192));
			if (!parsed || typeof parsed.file !== "string" || !parsed.file.trim()) throw new Error("Expected a scene file path.");
			if (parsed.id !== undefined && (typeof parsed.id !== "string" || !parsed.id)) throw new Error("Expected a scene id.");
			const nextFile = resolve(parsed.file), fresh = parsed.fresh === true;
			if (!fresh) readScene(nextFile);
			// The scene may only have moved, so its place is known before the open editor saves.
			const key = keyFor(idOf(parsed.id, nextFile), nextFile, fresh);
			const prev = preview, kept = await prev.save();
			// A scene that starts over, or whose folder is gone, has nothing left to keep.
			if (kept.error && !fresh && !kept.gone) return reply(409, { error: kept.error });
			if (fresh) resetScene(nextFile);
			const info = readScene(nextFile);
			preview = scenePreview(nextFile, false, key, !!relay);
			prev.close();
			reply(200, { ok: true, scope: info.scope, revision: info.revision });
		} catch (error) { reply(400, { error: error.message }); }
	};
	const server = createServer((req, res) => {
		const stop = status => { res.writeHead(status); res.end(); };
		const actual = server.address().port;
		if (!allow(req) || ![HOST + ":" + actual, "localhost:" + actual].includes(req.headers.host)) return stop(403);
		const path = req.url.split("?", 1)[0];
		try { decodeURI(path); } catch { return stop(400); }
		const search = req.url.slice(path.length);
		res.setHeader("X-Content-Type-Options", "nosniff");
		if (path === "/__cozyclay/scene") { void handleSwitch(req, res); return; }
		if (path === "/scene/edits") { void handleEdits(req, res); return; }
		if (relay?.(req, res, path)) return;
		if (routes && path.startsWith("/__cozyclay/") && routes(req, res, new URL(req.url, "http://" + req.headers.host))) return;
		if (preview.handle(req, res, path)) return;
		if (!["GET", "HEAD"].includes(req.method)) return stop(405);
		if (["/", "/scene", "/app", "/app/", "/app/index.html"].includes(path)) {
			res.setHeader("location", "/scene/" + search);
			return stop(302);
		}
		res.setHeader("Referrer-Policy", "no-referrer");
		res.setHeader("Content-Security-Policy", policy);
		res.setHeader("Cache-Control", path.startsWith("/assets/") ? "private, max-age=31536000, immutable" : "no-store");
		if (path === "/scene/" || path === "/scene/index.html") {
			try {
				const data = preview.inject(readFileSync(index, "utf8"));
				if (req.method === "GET") onOpen?.();
				res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Content-Length": Buffer.byteLength(data) });
				return res.end(req.method === "HEAD" ? undefined : data);
			} catch { return stop(503); }
		}
		if (!/^\/(?:(?:assets|fonts|icons|thumbs)|three(?:\/\w[\w.-]*)*)\/\w[\w.-]*\.\w+$/.test(path)) return stop(404);
		const target = resolve(dist, path.slice(1));
		const stat = statSync(target, { throwIfNoEntry: false });
		if (!stat?.isFile()) return stop(404);
		const mime = types[extname(target)] || "application/octet-stream";
		res.writeHead(200, { "Content-Type": mime + (mime.startsWith("text/") ? "; charset=utf-8" : ""), "Content-Length": stat.size });
		if (req.method === "HEAD") return res.end();
		createReadStream(target).on("error", () => res.destroy()).pipe(res);
	});
	server.once("close", () => preview.close());
	return new Promise((resolve, reject) => {
		server.once("error", reject);
		server.listen(port, HOST, () => {
			server.off("error", reject);
			resolve(server);
		});
	});
}
