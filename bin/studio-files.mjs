// The hosted site uses ordinary files. Installed launchers also understand the package's
// exact asset aliases and precompressed desktop files, even with an identity-only client.
import { createReadStream, existsSync, readFileSync, statSync } from "node:fs";
import { extname, join, resolve, sep } from "node:path";
import { pipeline } from "node:stream";
import { createBrotliDecompress } from "node:zlib";

const TYPES = {
	".html": "text/html; charset=utf-8",
	".js": "text/javascript; charset=utf-8",
	".mjs": "text/javascript; charset=utf-8",
	".css": "text/css; charset=utf-8",
	".json": "application/json; charset=utf-8",
	".wasm": "application/wasm",
	".woff2": "font/woff2",
	".fbx": "application/octet-stream",
	".png": "image/png",
	".jpg": "image/jpeg",
	".gif": "image/gif",
	".svg": "image/svg+xml",
	".ico": "image/x-icon",
};

const ROOT = resolve(import.meta.dirname, "..");
const DIST = join(ROOT, "dist");
const manifest = join(ROOT, "dist-runtime/wasm.json");
const moduleFile = "viewport/cc_viewport_bg.wasm";
const asset = existsSync(manifest) ? JSON.parse(readFileSync(manifest, "utf8"))[moduleFile] : null;
const wasmUrl = asset && join(DIST, "assets", asset);

export function findStudioFile(path) {
	if (!path.startsWith("/") || path.includes("\0")) return null;
	let target = resolve(DIST, "." + path);
	if (target !== DIST && !target.startsWith(DIST + sep)) return null;
	if (target === wasmUrl) target = join(ROOT, "src/kernel", moduleFile);
	else if (existsSync(target) && statSync(target).isDirectory()) target = join(target, "index.html");
	if (existsSync(target)) return statSync(target).isFile() ? target : null;
	if (/\.(?:wasm|[mc]?js|css|cclayproject)$/.test(target) && existsSync(target + ".br")) return target;
	return null;
}

export function serveFile(req, res, path) {
	const compressed = !existsSync(path);
	const file = compressed ? path + ".br" : path;
	const encoded = compressed && (req.headers["accept-encoding"] ?? "").split(",")
		.some(part => /^\s*br\s*(?:;\s*q\s*=\s*(?:1(?:\.0*)?|0?\.\d*[1-9]\d*)\s*)?$/i.test(part));
	res.writeHead(200, {
		"content-type": TYPES[extname(path).toLowerCase()] ?? "application/octet-stream",
		"cache-control": "no-cache",
		...(compressed ? { vary: "Accept-Encoding" } : {}),
		...(encoded ? { "content-encoding": "br" } : {}),
		...(!compressed || encoded ? { "content-length": statSync(file).size } : {}),
	});
	const streams = [createReadStream(file)];
	if (compressed && !encoded) streams.push(createBrotliDecompress());
	pipeline(...streams, res, () => {}); // pipeline also closes the reader on a cancelled request.
}
