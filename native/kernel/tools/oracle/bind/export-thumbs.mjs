#!/usr/bin/env node
// The JS thumbnails of a corpus of project documents, recorded as the page draws them (PORT-BIND.md, lane
// bind-export): renderSculptThumb (sculpt-thumb.js) of every distinct sculpt recipe of the active scenes, and
// renderMadeThumb (made-thumb.js) of every made card a closed turn leaves in them (made-card-collect.js, as
// made-autosave.js saves them). The tree's own vite dev server serves the modules (the page's three, React and the
// scene's object components); a headless browser on --cdp opens a blank page of it.
//   node export-thumbs.mjs --docs <dir of <id>.json> --plan <plan.json with [{ id }]> --out <dir> [--port 6450]
//        [--cdp 6451] [--limit n]
// Writes <out>/sculpt/<doc>-<n>.png, <out>/made/<doc>-t<turn>-<n>.png and <out>/thumbs.json (per picture: the
// document, the object ids drawn, the recipe or records' hash, the time). Exit 0 when every picture was drawn.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.docs || !opt.plan || !opt.out) { console.error("usage: node export-thumbs.mjs --docs <dir> --plan <plan.json> --out <dir> [--port 6450] [--cdp 6451] [--limit n]"); process.exit(2); }
const TREE = resolve(join(dirname(fileURLToPath(import.meta.url)), "../../../../.."));
const OUT = resolve(opt.out), PORT = Number(opt.port ?? 6450), CDP = Number(opt.cdp ?? 6451);
let ids = JSON.parse(readFileSync(resolve(opt.plan), "utf8")).map((d) => d.id);
if (opt.limit) ids = ids.slice(0, Number(opt.limit));
for (const sub of ["sculpt", "made"]) mkdirSync(join(OUT, sub), { recursive: true });

const { createServer } = await import(pathToFileURL(join(TREE, "node_modules/vite/dist/node/index.js")).href);
const docs = new Map(ids.map((id) => [id, readFileSync(join(resolve(opt.docs), `${id}.json`), "utf8")]));
const vite = await createServer({
	root: TREE,
	configFile: join(TREE, "vite.config.js"),
	logLevel: "error",
	server: { port: PORT, strictPort: true, host: "127.0.0.1", hmr: false },
	plugins: [{
		name: "thumbs-corpus",
		// the Studio's Canvas has put three's classes in the renderer's catalogue (extend) before any card is drawn;
		// made-thumb.js's own root relies on it, so the blank page does the same first
		resolveId: (id) => (id === "virtual:thumbs-prep" ? "\0thumbs-prep" : null),
		load: (id) => (id === "\0thumbs-prep" ? "import * as THREE from \"three\"; import { extend } from \"@react-three/fiber\"; extend(THREE); export const ready = true;" : null),
		configureServer(server) {
			server.middlewares.use((req, res, next) => {
				const path = (req.url || "").split("?")[0];
				if (path === "/thumbs.html") { res.setHeader("content-type", "text/html"); return res.end("<!doctype html><meta charset=\"utf-8\"><title>thumbs</title><body></body>"); }
				if (path.startsWith("/thumbs-doc/")) { const t = docs.get(path.slice(12)); if (!t) { res.statusCode = 404; return res.end(); } res.setHeader("content-type", "application/json"); return res.end(t); }
				next();
			});
		},
	}],
});
await vite.listen();

const CHROME = [process.env.CHROME_PATH, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].filter(Boolean).find(existsSync);
const FLAGS = (process.env.CHROME_FLAGS || (process.platform === "darwin" ? "--use-angle=metal --enable-gpu --ignore-gpu-blocklist --force-device-scale-factor=1 --disable-features=CalculateNativeWinOcclusion" : "--enable-gpu --ignore-gpu-blocklist --use-angle=vulkan --enable-features=Vulkan --password-store=basic")).split(/\s+/).filter(Boolean);
const profile = mkdtempSync(join(tmpdir(), "export-thumbs-"));
const chrome = spawn(CHROME, ["--headless=new", `--remote-debugging-port=${CDP}`, `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--disable-renderer-backgrounding", "--disable-background-timer-throttling", ...FLAGS, "about:blank"], { stdio: "ignore" });
const gone = new Promise((ok) => chrome.once("exit", ok));
const stop = async () => { try { chrome.kill("SIGKILL"); } catch {} await gone; await vite.close(); rmSync(profile, { recursive: true, force: true }); };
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
// the dev server optimizes the page's dependencies on their first load and answers the old ones 504 meanwhile: the
// page is opened again until its modules load
let renderer = null;
for (let tries = 0; tries < 4 && renderer === null; tries++) {
	await send("Page.navigate", { url: `http://127.0.0.1:${PORT}/thumbs.html` });
	await new Promise((r) => setTimeout(r, 1000 + tries * 4000));
	try { renderer = await loadModules(); } catch (e) { if (tries === 3) { await stop(); throw e; } }
}
function loadModules() { return evaluate(`(async () => {
	await import("/@id/__x00__thumbs-prep");
	window.sculptThumb = await import("/src/sculpt-thumb.js");
	window.madeThumb = await import("/src/made-thumb.js");
	window.madeCollect = await import("/src/made-card-collect.js");
	const gl = document.createElement("canvas").getContext("webgl2"), ext = gl?.getExtension("WEBGL_debug_renderer_info");
	return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unknown";
})()`); }

const hash = (v) => createHash("sha256").update(JSON.stringify(v)).digest("hex").slice(0, 16);
const record = { started: new Date().toISOString(), renderer, sculpt: [], made: [] };
let drawn = 0, failed = 0;
const seen = new Set();
const t0 = Date.now();
for (const id of ids) {
	const out = await evaluate(`(async () => {
		const doc = await (await fetch("/thumbs-doc/${id}")).json();
		const scene = doc.scenes.scenes.find((s) => s.id === doc.scenes.activeSceneId) ?? doc.scenes.scenes[0];
		const objects = scene?.objects ?? [];
		const sculpts = objects.filter((o) => o?.renderer === "sculpt" && o.recipe).map((o) => ({ id: o.id, recipe: o.recipe }));
		const turns = [...new Set(objects.map((o) => o?.made?.turn).filter((t) => Number.isFinite(t)))];
		const cards = [];
		for (const turn of turns) for (const rootId of window.madeCollect.collectMadeRoots(objects, turn)) {
			const card = window.madeCollect.madeCardFromRoot(objects, rootId, { sceneId: scene.id, madeAt: 0 });
			cards.push({ turn, rootId, records: card.records });
		}
		return { sculpts, cards };
	})()`);
	let n = 0;
	for (const s of out.sculpts) {
		const key = hash(s.recipe);
		if (seen.has(key)) continue;
		seen.add(key);
		const t = Date.now();
		const url = await evaluate(`window.sculptThumb.renderSculptThumb(${JSON.stringify(s.recipe)})`);
		const name = `${id}-${n++}`;
		if (typeof url === "string" && url.startsWith("data:image/png;base64,")) { writeFileSync(join(OUT, "sculpt", `${name}.png`), Buffer.from(url.slice(22), "base64")); drawn++; } else failed++;
		record.sculpt.push({ name, doc: id, object: s.id, recipe: key, recipeJson: s.recipe, ms: Date.now() - t, drawn: typeof url === "string" });
	}
	let m = 0;
	for (const c of out.cards) {
		const t = Date.now();
		const url = await evaluate(`window.madeThumb.renderMadeThumb(${JSON.stringify(c.records)})`);
		const name = `${id}-t${c.turn}-${m++}`;
		if (typeof url === "string" && url.startsWith("data:image/png;base64,")) { writeFileSync(join(OUT, "made", `${name}.png`), Buffer.from(url.slice(22), "base64")); drawn++; } else failed++;
		record.made.push({ name, doc: id, root: c.rootId, turn: c.turn, records: c.records, ms: Date.now() - t, drawn: typeof url === "string" });
	}
	process.stdout.write(`${id} sculpt ${n} made ${m}\n`);
}
record.ms = Date.now() - t0; record.drawn = drawn; record.failed = failed;
writeFileSync(join(OUT, "thumbs.json"), JSON.stringify(record, null, "\t"));
ws.close();
await stop();
console.log(JSON.stringify({ docs: ids.length, renderer, sculpt: record.sculpt.length, made: record.made.length, drawn, failed, ms: record.ms }));
process.exit(failed ? 1 : 0);
