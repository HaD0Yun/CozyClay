import { createServer } from "node:http";
import { createReadStream, readFileSync, statSync } from "node:fs";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createHostGate, takeHostSecret } from "../host-secret.mjs";
import { readScene } from "./file.mjs";
import { sceneChannel } from "./channel.mjs";

const dist = fileURLToPath(new URL("../../dist/scene-node/", import.meta.url));
const types = { ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
	".woff2": "font/woff2", ".txt": "text/plain", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".png": "image/png", ".webp": "image/webp" };
const HOST = "127.0.0.1";
const policy = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; worker-src 'self' blob:; connect-src 'self' blob: data:; frame-ancestors 'self'; base-uri 'none'; object-src 'none'";

// Vite and the installed launcher must serve the exact bytes whose hash the
// editor requested. A rename between the HTML and module requests yields 409.
export function scenePreview(file, defaultScene = false) {
	const channel = sceneChannel(file);
	const bundled = file === resolve(dist, "scene/content.js");
	const example = file === fileURLToPath(new URL("../../scene/content.js", import.meta.url));
	return {
		inject(html) {
			const { revision, scope } = readScene(file);
			const storageKey = bundled ? "bundled" : example ? "" : scope;
			return html.replace("</head>",
				'<meta name="cozyclay-scene" content="' + revision + '" data-scope="' + storageKey + '"' +
				(defaultScene ? ' data-default' : '') + '></head>');
		},
		handle(req, res, path) {
			if (["/scene/events", "/scene/query", "/scene/reply"].includes(path)) {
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

export function serveScene({ port, file, defaultScene, hostSecret = takeHostSecret(), routes, onOpen }) {
	const allow = createHostGate(hostSecret);
	const index = resolve(dist, "scene/index.html");
	if (!statSync(index, { throwIfNoEntry: false })?.isFile()) throw new Error("Scene editor not built. Run npm run build:scene first.");
	readScene(file);
	const preview = scenePreview(file, defaultScene);
	const server = createServer((req, res) => {
		const stop = status => { res.writeHead(status); res.end(); };
		const actual = server.address().port;
		if (!allow(req) || ![HOST + ":" + actual, "localhost:" + actual].includes(req.headers.host)) return stop(403);
		const path = req.url.split("?", 1)[0];
		try { decodeURI(path); } catch { return stop(400); }
		const search = req.url.slice(path.length);
		res.setHeader("X-Content-Type-Options", "nosniff");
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
		if (!/^\/(assets|fonts|icons|thumbs)\/[\w.-]+\.\w+$/.test(path)) return stop(404);
		const target = resolve(dist, path.slice(1));
		const stat = statSync(target, { throwIfNoEntry: false });
		if (!stat?.isFile()) return stop(404);
		const mime = types[extname(target)] || "application/octet-stream";
		res.writeHead(200, { "Content-Type": mime + (mime.startsWith("text/") ? "; charset=utf-8" : ""), "Content-Length": stat.size });
		if (req.method === "HEAD") return res.end();
		createReadStream(target).on("error", () => res.destroy()).pipe(res);
	});
	return new Promise((resolve, reject) => {
		server.once("error", reject);
		server.listen(port, HOST, () => {
			server.off("error", reject);
			resolve(server);
		});
	});
}
