#!/usr/bin/env node
// The page's export frames of the picture corpus, drawn by the viewport module's export entry points (crate
// cc-viewport export.rs) through src/kernel/bind/export.js on the browser's WebGPU device, named as the JS reference
// run names its frames (run-js.mjs), so compare.mjs and sheet.mjs read the two runs side by side (PORT-BIND.md, lane
// bind-export).
//   node export-frames.mjs --corpus <picture corpus> --out <dir> [--module <dir of cc_viewport.js>] [--port 5885]
//        [--cdp 5886] [--only id,id] [--limit n] [--video <doc>:<from>-<to>] [--vendor <dir holding mediabunny>]
// The page is a blank page of a small server this tool runs on --port (the tree under /tree/, the module under
// /module/, each document under /doc/<id>, frames posted back to /frame/<doc>/<name>); a headless Chrome on --cdp
// opens it. Each document is read as the page reads a file on open (video-frames.mjs asOpened: the Studio's shot reader
// for shot documents older than version 8), then every planned frame of every finish the JS drew is drawn at
// 1920 x 1080 through the shot view, a frame no shot owns through the timeline view, and said so.
// --video draws that range as the page's video (export.js exportVideo: WebCodecs, MP4) and writes it to
// <out>/video/<doc>.mp4 with its record; it needs the muxer's package (--vendor: a folder with mediabunny/).
// Each document is drawn in the figure look the plan says its JS reference was launched with (`--look <name>`: every
// document in that one): the page's launch value window.__COZYCLAY_FIGURE__ is set to it and handed to the module with
// `view.launch` (src/kernel/bind/overlays.js launchValues), as a page served by a Studio started with that look.
// Writes <out>/<doc>/<finish>-f<frame>.png and <out>/run.json. Exit 0 when every frame was drawn.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.corpus || !opt.out) { console.error("usage: node export-frames.mjs --corpus <dir> --out <dir> [--module <dir>] [--port 5885] [--cdp 5886] [--only id,id] [--limit n] [--video doc:from-to] [--vendor dir] [--look name]"); process.exit(2); }
const HERE = dirname(fileURLToPath(import.meta.url));
const TREE = resolve(join(HERE, "../../../../.."));
const CORPUS = resolve(opt.corpus), OUT = resolve(opt.out), MODULE = resolve(opt.module ?? join(TREE, "src/kernel/viewport"));
const PORT = Number(opt.port ?? 5885), CDP = Number(opt.cdp ?? 5886);
const { readPng, writePng } = await import(join(TREE, "native/kernel/tools/oracle/picture/png.mjs"));
void readPng;
const { readShotAuthoringDocument, createShotAuthoringDocument } = await import(join(TREE, "src/shot-authoring.js"));
function asOpened(text) {
	const doc = JSON.parse(text);
	let read = 0;
	for (const scene of doc?.scenes?.scenes ?? []) {
		const sd = scene.shotDocument;
		if (sd && typeof sd === "object" && sd.version < 8) { const r = readShotAuthoringDocument(sd); if (r.state) { scene.shotDocument = createShotAuthoringDocument(r.state); read++; } }
	}
	return { doc, read };
}
const plan = JSON.parse(readFileSync(join(CORPUS, "plan.json"), "utf8"));
const lookOf = (d) => opt.look ?? d?.look ?? "";
/** Page code that makes `look` the page's launch look and hands it to the export module (`view.launch`). */
const launchIn = (look) => `{ window.__COZYCLAY_FIGURE__ = ${JSON.stringify(look)}; window.__COZYCLAY_MOTION_ENGINE__ = "";
		const { launchValues } = await import("/tree/src/kernel/bind/launch.js");
		const { module } = await window.ex.loadExport(new URL("/module/cc_viewport.js", location.href));
		const r = JSON.parse(module.call(JSON.stringify({ id: 0, method: "view.launch", params: launchValues() })));
		if (!r?.ok) return { error: "view.launch: " + JSON.stringify(r?.error ?? r) }; }`;
let docs = plan.docs;
if (opt.only) { const only = new Set(opt.only.split(",")); docs = docs.filter((d) => only.has(d.id)); }
if (opt.limit) docs = docs.slice(0, Number(opt.limit));
mkdirSync(OUT, { recursive: true });

// ---- the page's server
const TYPES = { ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".json": "application/json", ".html": "text/html" };
const opened = new Map();
const vendorMap = opt.vendor ? `<script type="importmap">${JSON.stringify({ imports: { mediabunny: "/vendor/mediabunny/dist/bundles/mediabunny.mjs" } })}</script>` : "";
const PAGE = `<!doctype html><meta charset="utf-8"><title>export</title>${vendorMap}<body></body>`;
const inside = (root, path) => { const p = normalize(join(root, decodeURIComponent(path))); return p.startsWith(root) ? p : null; };
const server = createServer((req, res) => {
	const url = new URL(req.url, `http://127.0.0.1:${PORT}`);
	const send = (code, body, type = "text/plain") => { res.writeHead(code, { "content-type": type, "cache-control": "no-store" }); res.end(body); };
	if (req.method === "POST" && url.pathname.startsWith("/frame/")) {
		const [, , doc, name, w, h] = url.pathname.split("/");
		const parts = [];
		req.on("data", (c) => parts.push(c));
		req.on("end", () => {
			const rgba = new Uint8Array(Buffer.concat(parts));
			if (name === "video.mp4") writeFileSync(join(OUT, "video", `${doc}.mp4`), rgba);
			else { mkdirSync(join(OUT, doc), { recursive: true }); writeFileSync(join(OUT, doc, `${name}.png`), writePng({ width: Number(w), height: Number(h), rgba })); }
			send(200, "ok");
		});
		return;
	}
	if (url.pathname === "/") return send(200, PAGE, "text/html");
	if (url.pathname.startsWith("/doc/")) { const t = opened.get(url.pathname.slice(5)); return t ? send(200, t, "application/json") : send(404, "no doc"); }
	const roots = [["/tree/", TREE], ["/module/", MODULE], ...(opt.vendor ? [["/vendor/", resolve(opt.vendor)]] : [])];
	for (const [prefix, root] of roots) {
		if (!url.pathname.startsWith(prefix)) continue;
		const file = inside(root, url.pathname.slice(prefix.length));
		if (!file || !existsSync(file)) return send(404, "not found");
		return send(200, readFileSync(file), TYPES[extname(file)] ?? "application/octet-stream");
	}
	send(404, "not found");
});
await new Promise((ok) => server.listen(PORT, "127.0.0.1", ok));

// ---- the browser
const CHROME = [process.env.CHROME_PATH, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].filter(Boolean).find(existsSync);
const FLAGS = (process.env.CHROME_FLAGS || (process.platform === "darwin" ? "--use-angle=metal --enable-gpu --ignore-gpu-blocklist --force-device-scale-factor=1 --disable-features=CalculateNativeWinOcclusion" : "--enable-gpu --ignore-gpu-blocklist --enable-unsafe-webgpu --enable-features=Vulkan --use-angle=vulkan --password-store=basic")).split(/\s+/).filter(Boolean);
const profile = mkdtempSync(join(tmpdir(), "export-frames-"));
const chrome = spawn(CHROME, ["--headless=new", `--remote-debugging-port=${CDP}`, `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--disable-renderer-backgrounding", "--disable-background-timer-throttling", ...FLAGS, "about:blank"], { stdio: "ignore" });
const gone = new Promise((ok) => chrome.once("exit", ok));
const stop = async () => { try { chrome.kill("SIGKILL"); } catch {} server.close(); await gone; rmSync(profile, { recursive: true, force: true }); };
let target = null;
for (let i = 0; i < 100 && !target; i++) { try { target = (await (await fetch(`http://127.0.0.1:${CDP}/json`)).json()).find((t) => t.type === "page"); } catch { await new Promise((r) => setTimeout(r, 200)); } }
if (!target) { await stop(); throw new Error("no Chrome on the CDP port"); }
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(new Error("CDP connect failed")); });
let next = 1; const pending = new Map();
ws.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.no(new Error(m.error.message)) : p.ok(m.result); } };
const send = (method, params = {}) => new Promise((ok, no) => { const id = next++; pending.set(id, { ok, no }); ws.send(JSON.stringify({ id, method, params })); });
const evaluate = async (expression) => {
	const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
	if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
	return r.result?.value;
};
await send("Page.navigate", { url: `http://127.0.0.1:${PORT}/` });
await new Promise((r) => setTimeout(r, 1000));
const device = await evaluate(`(async () => { const ex = await import("/tree/src/kernel/bind/export.js"); window.ex = ex; return (await ex.loadExport(new URL("/module/cc_viewport.js", location.href))).device; })()`);

const run = { started: new Date().toISOString(), device, module: MODULE, docs: {} };
let drawn = 0, failed = 0;
const t0 = Date.now();
for (const d of docs) {
	const rec = run.docs[d.id] = { look: lookOf(d), frames: {} };
	const { doc, read } = asOpened(readFileSync(join(CORPUS, "docs", `${d.id}.json`), "utf8"));
	if (read) rec.shotDocumentRead = read;
	opened.set(d.id, JSON.stringify(doc));
	const asks = [];
	for (const finish of [d.finish, ...(d.off && d.finish === "toon" ? ["off"] : [])]) for (const f of d.frames) asks.push({ name: `${finish}-f${f}`, frame: f, toon: finish !== "off" });
	const out = await evaluate(`(async () => {
		${launchIn(lookOf(d))}
		const text = await (await fetch("/doc/${d.id}")).text();
		const out = {};
		let held;
		try { held = await window.ex.openExport(text, { from: new URL("/module/cc_viewport.js", location.href) }); } catch (e) { return { error: String(e?.message ?? e) }; }
		try {
			for (const a of ${JSON.stringify(asks)}) {
				const t = performance.now();
				let view = "shot", got;
				try { got = await held.frame(a.frame, { view, width: 1920, height: 1080, toon: a.toon }); }
				catch (e) {
					if (!String(e?.message ?? e).startsWith("no shot")) { out[a.name] = { error: String(e?.message ?? e) }; continue; }
					view = "timeline";
					try { got = await held.frame(a.frame, { view, width: 1920, height: 1080, toon: a.toon }); } catch (e2) { out[a.name] = { view, error: String(e2?.message ?? e2) }; continue; }
				}
				const ms = performance.now() - t;
				await fetch("/frame/${d.id}/" + a.name + "/" + got.width + "/" + got.height, { method: "POST", body: got.rgba });
				out[a.name] = { ms: Math.round(ms * 10) / 10, view, sign: got.record.sign, lettered: got.record.lettered, skipped: got.record.skipped };
			}
		} finally { held.close(); }
		return out;
	})()`);
	opened.delete(d.id);
	if (out.error) { rec.error = out.error; failed += asks.length; continue; }
	for (const [k, v] of Object.entries(out)) { rec.frames[k] = v; if (v.error) failed++; else drawn++; }
	process.stdout.write(`${d.id} ${Object.keys(out).length}\n`);
}
run.ms = Date.now() - t0; run.drawn = drawn; run.failed = failed;

if (opt.video) {
	const [doc, span] = opt.video.split(":"), [from, to] = span.split("-").map(Number);
	mkdirSync(join(OUT, "video"), { recursive: true });
	const { doc: json } = asOpened(readFileSync(join(CORPUS, "docs", `${doc}.json`), "utf8"));
	opened.set(doc, JSON.stringify(json));
	run.video = await evaluate(`(async () => {
		${launchIn(lookOf(plan.docs.find((x) => x.id === doc)))}
		const text = await (await fetch("/doc/${doc}")).text();
		const t = performance.now();
		const made = await window.ex.exportVideo({ document: text, startFrame: ${from}, endFrame: ${to}, fps: 24, width: 1920, height: 1080, view: "timeline" });
		const ms = performance.now() - t;
		await fetch("/frame/${doc}/video.mp4/0/0", { method: "POST", body: await made.blob.arrayBuffer() });
		return { ms: Math.round(ms), frameCount: made.frameCount, encodedFrameCount: made.encodedFrameCount, width: made.width, height: made.height, fps: made.fps, codec: made.codec, mimeType: made.mimeType };
	})()`);
}
writeFileSync(join(OUT, "run.json"), JSON.stringify(run, null, "\t"));
ws.close();
await stop();
console.log(JSON.stringify({ docs: docs.length, drawn, failed, ms: run.ms, device, out: OUT, video: run.video ?? null }));
process.exit(failed ? 1 : 0);
