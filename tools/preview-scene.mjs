// Local-only host for the independent Three.js scene node. Serve the current
// trusted scene file directly so edits need a reload, not a new UI build.
import { createServer } from "node:http";
import { createReadStream, statSync } from "node:fs";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { POSER_MODEL } from "../src/poser/config.js";

const root = fileURLToPath(new URL("../", import.meta.url));
const dist = resolve(root, "dist/scene-node");
const types = { ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".html": "text/html",
  ".woff2": "font/woff2", ".txt": "text/plain", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".png": "image/png" };
const port = Number(process.argv[2] || 5196);
const HOST = "127.0.0.1";
const server = createServer((req, res) => {
  const stop = (status) => { res.writeHead(status); res.end(); };
  if (req.headers.host !== HOST + ":" + port && req.headers.host !== "localhost:" + port) return stop(403);
  if (!["GET", "HEAD"].includes(req.method)) return stop(405);
  const url = req.url.split("?")[0];
  if (url === "/" || url === "/scene") {
    res.setHeader("location", "/scene/");
    return stop(302);
  }
  let file;
  if (url === "/scene/" || url === "/scene/index.html") file = resolve(dist, "scene/index.html");
  else if (url === "/scene/content.js") file = resolve(root, "scene/content.js");
  else if (/^\/fonts\/[\w.-]+\.(woff2|txt)$/.test(url) || /^\/icons\/[\w.-]+\.(svg|png)$/.test(url) || url === POSER_MODEL.url) file = resolve(root, "public" + url);
  else if (/^\/assets\/[\w.-]+\.[\w]+$/.test(url)) file = resolve(dist, url.slice(1));
  else return stop(404);
  const stat = statSync(file, { throwIfNoEntry: false });
  if (!stat?.isFile()) return stop(404);
  const mime = types[extname(file)] || "application/octet-stream";
  res.writeHead(200, {
    "Content-Type": mime + (mime.startsWith("text/") ? "; charset=utf-8" : ""),
    "Content-Length": stat.size,
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "no-referrer",
    "Content-Security-Policy": "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; worker-src 'self' blob:; connect-src 'self' blob: data:; frame-ancestors 'self'; base-uri 'none'; object-src 'none'",
    "Cache-Control": url.startsWith("/assets/") ? "private, max-age=31536000, immutable" : "no-store",
  });
  if (req.method === "HEAD") return res.end();
  createReadStream(file).on("error", () => res.destroy()).pipe(res);
});
server.listen(port, HOST, () => console.log("http://" + HOST + ":" + port + "/scene/"));
