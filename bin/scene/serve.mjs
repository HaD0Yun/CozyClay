import { createServer } from "node:http";
import { createReadStream, readFileSync, statSync } from "node:fs";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readScene } from "./file.mjs";
import { sceneChannel } from "./channel.mjs";

const dist = fileURLToPath(new URL("../../dist/scene-node/", import.meta.url));
const types = { ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
	".woff2": "font/woff2", ".txt": "text/plain", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".png": "image/png", ".webp": "image/webp" };
const HOST = "127.0.0.1";
const policy = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; worker-src 'self' blob:; connect-src 'self' blob: data:; frame-ancestors 'self'; base-uri 'none'; object-src 'none'";

export function serveScene({ port, file }) {
	readScene(file);
	const index = resolve(dist, "scene/index.html");
	if (!statSync(index, { throwIfNoEntry: false })?.isFile()) throw new Error("Scene editor not built. Run npm run build:scene first.");
	const channel = sceneChannel(file);
	const server = createServer((req, res) => {
		const stop = status => { res.writeHead(status); res.end(); };
		const actual = server.address().port;
		if (![HOST + ":" + actual, "localhost:" + actual].includes(req.headers.host)) return stop(403);
		const [path, search] = req.url.split("?");
		if (["/scene/events", "/scene/query", "/scene/reply"].includes(path)) return channel(req, res, path);
		if (!["GET", "HEAD"].includes(req.method)) return stop(405);
		if (path === "/" || path === "/scene") {
			res.setHeader("location", "/scene/");
			return stop(302);
		}
		res.setHeader("X-Content-Type-Options", "nosniff");
		res.setHeader("Referrer-Policy", "no-referrer");
		res.setHeader("Content-Security-Policy", policy);
		res.setHeader("Cache-Control", path.startsWith("/assets/") ? "private, max-age=31536000, immutable" : "no-store");
		if (path === "/scene/" || path === "/scene/index.html" || path === "/scene/content.js") {
			try {
				const { revision, source, scope } = readScene(file);
				const script = path.endsWith(".js");
				const storageKey = file === fileURLToPath(new URL("../../scene/content.js", import.meta.url)) ? "" : scope;
				const expected = new URLSearchParams(search).get("revision");
				if (script && expected && expected !== revision) return stop(409);
				const data = script ? source : readFileSync(index, "utf8").replace("</head>",
					'<meta name="cozyclay-scene" content="' + revision + '" data-scope="' + storageKey + '"></head>');
				res.writeHead(200, { "Content-Type": (script ? "text/javascript" : "text/html") + "; charset=utf-8",
					"Content-Length": Buffer.byteLength(data) });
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
		server.listen(port, HOST, () => resolve(server));
	});
}
