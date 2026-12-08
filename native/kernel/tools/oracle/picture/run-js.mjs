#!/usr/bin/env node
// The JS original's pictures of the picture corpus (extract.mjs): the Studio of a tree in a headless Chrome draws
// every planned frame the way the video export draws it (`cclay live capture --frames`: the cast posed and the shot
// camera parked at that frame), and page-hook.js records what three.js drew it from.
//   node run-js.mjs --tree <dir> --corpus <dir> --out <dir> --port-base <n> [--only id,id] [--looks cube,block] [--limit n]
// Ports: <n> Studio, <n>+1 live hub, <n>+2 Chrome CDP (each must be free). Per document and frame it writes, under
// <out>/<doc>/:
//   <finish>-f<frame>.png          the captured frame (the reference picture)
//   <finish>-f<frame>.scene.json   the draws of that capture: calls (every render call, its target, and for the middle frame of a traced
//                                  document each target read back), dumps (the scene as three was about to draw it)
//   pass-<kind>-f<frame>.png/.scene.json  the depth and normal passes (documents planned with passes)
// and every array of geometry, texture or read-back once, by SHA-256, under <out>/blobs/<hash>.bin.
// <out>/run.json: per document what was opened and drawn, the renderer string, errors. Exit 0 when every planned
// document was drawn, 1 when some failed (run.json says which), 2 on a bad command line or a port in use.
// The finish: a box project draws in the plain look whatever the setting; any other in the toon look, and in the
// stock draw for documents planned with off (window.__cozyFinish, the Studio's own hook).
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.tree || !opt.corpus || !opt.out || !Number(opt["port-base"])) {
	console.error("usage: node run-js.mjs --tree <dir> --corpus <dir> --out <dir> --port-base <n> [--only id,id] [--looks a,b] [--limit n]");
	process.exit(2);
}
const TREE = resolve(opt.tree), CORPUS = resolve(opt.corpus), OUT = resolve(opt.out), BASE = Number(opt["port-base"]);
const PORT = { studio: BASE, live: BASE + 1, cdp: BASE + 2 };
const HOOK = readFileSync(new URL("./page-hook.js", import.meta.url), "utf8");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const answers = async (url) => { try { return (await fetch(url, { signal: AbortSignal.timeout(3000) })).ok; } catch { return false; } };
const portFree = (port) => new Promise((done) => { const p = createServer(); p.once("error", () => done(false)); p.listen({ port, host: "127.0.0.1" }, () => p.close(() => done(true))); });
const until = async (what, probe, ms, step = 500) => { const t0 = Date.now(); for (;;) { const v = await probe().catch(() => null); if (v) return v; if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what}`); await sleep(step); } };

const plan = JSON.parse(readFileSync(join(CORPUS, "plan.json"), "utf8"));
let docs = plan.docs;
if (opt.only) { const only = new Set(opt.only.split(",")); docs = docs.filter((d) => only.has(d.id)); }
if (opt.looks) { const looks = new Set(opt.looks.split(",")); docs = docs.filter((d) => looks.has(d.look)); }
if (opt.limit) docs = docs.slice(0, Number(opt.limit));
mkdirSync(join(OUT, "blobs"), { recursive: true });
const runPath = join(OUT, "run.json");
const run = existsSync(runPath) ? JSON.parse(readFileSync(runPath, "utf8")) : { started: new Date().toISOString(), tree: TREE, docs: {} };
const save = () => writeFileSync(runPath, JSON.stringify(run, null, "\t"));

const started = [];
const start = (command, args, options = {}) => { const child = spawn(command, args, { ...options, detached: true }); started.push(child); return child; };
async function stopAll() {
	for (const signal of ["SIGTERM", "SIGKILL"]) {
		for (const child of started) { try { process.kill(-child.pid, signal); } catch { /* gone */ } }
		for (let i = 0; i < 30 && started.some((c) => c.exitCode === null && c.signalCode === null); i++) await sleep(200);
	}
	started.length = 0;
	for (let i = 0; i < 40; i++) { const free = await Promise.all(Object.values(PORT).map(portFree)); if (free.every(Boolean)) return true; await sleep(300); }
	return false;
}
for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(sig, async () => { await stopAll(); process.exit(1); });

// ---- one Studio + Chrome per figure look ----------------------------------------------------------------------
async function openStudio(look) {
	for (const [name, port] of Object.entries(PORT)) if (!(await portFree(port))) throw Object.assign(new Error(`port ${port} (${name}) is in use`), { exit: 2 });
	const config = mkdtempSync(join(tmpdir(), "picture-oracle-config-")), profile = mkdtempSync(join(tmpdir(), "picture-oracle-profile-"));
	const studio = start(process.execPath, ["tools/lowvis/pi/try.mjs", "--viewer", String(PORT.studio), "--live", String(PORT.live), "--no-direct", "--figure", look], { cwd: TREE, stdio: "ignore", env: { ...process.env, COZYCLAY_CONFIG_DIR: config } });
	for (let i = 0; !(await answers(`http://127.0.0.1:${PORT.studio}/app/`)); i++) { if (studio.exitCode !== null || i > 400) throw new Error(`the Studio did not start on ${PORT.studio}`); await sleep(500); }
	const mac = process.platform === "darwin";
	const chromePath = mac ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : "/usr/bin/google-chrome";
	const gpu = mac ? ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist", "--enable-webgl", "--disable-features=CalculateNativeWinOcclusion"]
		: ["--password-store=basic", "--use-gl=angle", "--use-angle=gl-egl", "--ignore-gpu-blocklist", "--enable-gpu", "--enable-webgl"];
	start(chromePath, ["--headless=new", ...gpu, "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows", "--no-first-run", "--no-default-browser-check",
		"--window-size=1438,979", "--force-device-scale-factor=1", "--hide-scrollbars", "--lang=en-US", `--remote-debugging-port=${PORT.cdp}`, `--user-data-dir=${profile}`, "about:blank"], { stdio: "ignore" });
	for (let i = 0; !(await answers(`http://127.0.0.1:${PORT.cdp}/json/version`)); i++) { if (i > 300) throw new Error(`Chrome did not open ${PORT.cdp}`); await sleep(100); }
	const page = (await (await fetch(`http://127.0.0.1:${PORT.cdp}/json`)).json()).find((t) => t.type === "page");
	const ws = new WebSocket(page.webSocketDebuggerUrl);
	await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = () => fail(new Error("no CDP socket")); });
	let id = 1; const waiting = new Map(), log = [];
	ws.onmessage = (e) => {
		const m = JSON.parse(e.data);
		if (m.method === "Runtime.exceptionThrown") log.push(`EXCEPTION ${m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text}`.slice(0, 300));
		const p = waiting.get(m.id); if (!p) return; waiting.delete(m.id); m.error ? p.fail(new Error(m.error.message)) : p.ok(m.result);
	};
	const send = (method, params = {}) => new Promise((ok, fail) => { waiting.set(id, { ok, fail }); ws.send(JSON.stringify({ id: id++, method, params })); });
	// every evaluation is bounded: a page that stops answering fails its document instead of holding the run
	const ev = async (expression, ms = 240_000) => { let timer; const r = await Promise.race([send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }), new Promise((_, fail) => { timer = setTimeout(() => fail(new Error(`the page did not answer within ${ms / 1000} s`)), ms); })]).finally(() => clearTimeout(timer)); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
	await send("Runtime.enable"); await send("Page.enable");
	await send("Page.navigate", { url: `http://127.0.0.1:${PORT.studio}/app/` });
	await until("the Studio page", async () => { const s = await ev(`(() => { const reload = [...document.querySelectorAll('button')].find(b => b.innerText.trim() === 'Reload the studio'); if (reload) { reload.click(); return 'reload'; } return window.__cozyclay?.runStudioAction ? 'ready' : 'loading'; })()`); if (s === "reload") await sleep(3500); return s === "ready"; }, 300_000, 1000);
	const renderer = await ev(`(() => { try { const gl = document.createElement('canvas').getContext('webgl2'); const x = gl.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : 'unknown'; } catch (e) { return String(e); } })()`);
	await ev(HOOK);
	const installed = await ev(`window.__picture.install()`);
	if (!installed.ok) throw new Error(`hook: ${installed.why}`);
	return { ev, ws, log, renderer, installed, cleanup: () => { try { ws.close(); } catch { /* closed */ } for (const d of [config, profile]) rmSync(d, { recursive: true, force: true }); } };
}

// a long string out of the page in slices
async function bigString(ev, expression) {
	const n = await ev(`(async () => { window.__picOut = await (${expression}); return window.__picOut.length; })()`);
	let s = ""; for (let at = 0; at < n; at += 4_000_000) s += await ev(`window.__picOut.slice(${at}, ${at + 4_000_000})`);
	await ev(`(delete window.__picOut, 1)`);
	return s;
}
async function fetchBlobs(ev, list) {
	for (const [hash, size] of list) {
		const file = join(OUT, "blobs", `${hash}.bin`);
		if (!existsSync(file)) { const parts = []; for (let at = 0; at < size; at += 3 << 20) parts.push(Buffer.from(await ev(`window.__picture.read(${JSON.stringify(hash)}, ${at}, ${3 << 20})`), "base64")); writeFileSync(file, Buffer.concat(parts)); }
	}
	await ev(`window.__picture.drop(${JSON.stringify(list.map(([h]) => h))})`);
}
// what the stage shows, cheaply: visible meshes and lines of the scene the page last drew, and their vertices
const sceneSignature = `(() => { const root = window.__picture?.scene; if (!root) return 'none'; let meshes = 0, verts = 0; root.traverse(n => { if ((n.isMesh || n.isLine) && n.visible) { meshes++; verts += n.geometry?.attributes?.position?.count ?? 0; } }); return meshes + ':' + verts; })()`;

function capture(frame, dir) {
	const r = spawnSync(process.execPath, [join(TREE, "bin/cozyclay.mjs"), "live", "capture", "--frames", String(frame), "--out-dir", dir, "--force"], { cwd: TREE, encoding: "utf8", env: { ...process.env, COZYCLAY_LIVE_PORT: String(PORT.live) }, timeout: 300_000 });
	const png = join(dir, `${String(frame).padStart(6, "0")}.png`);
	if (r.status !== 0 || !existsSync(png)) throw new Error(`capture of frame ${frame} failed: ${(r.stderr || r.stdout || "").slice(-300)}`);
	return png;
}

async function drawDoc(S, d) {
	const rec = run.docs[d.id] = { look: d.look, finish: d.finish, frames: {}, errors: [] };
	const dir = join(OUT, d.id); mkdirSync(dir, { recursive: true });
	const text = readFileSync(join(CORPUS, "docs", `${d.id}.json`), "utf8"), doc = JSON.parse(text);
	const scene = (doc.scenes.scenes.find((s) => s.id === doc.scenes.activeSceneId) ?? doc.scenes.scenes[0]);
	const t0 = Date.now();
	const opened = await S.ev(`(async () => { try { const r = await window.__cozyclay.runStudioAction("project.open", { serialized: ${JSON.stringify(text)} }); return r ? { ok: true } : { ok: false, why: "refused" }; } catch (e) { return { ok: false, why: String(e?.message ?? e).slice(0, 300) }; } })()`);
	rec.open = opened;
	if (!opened.ok) throw new Error(`project.open: ${opened.why}`);
	await S.ev(`(window.__cozyclay.setPlaying(false), 1)`);
	const cast = scene.stage?.characters?.length ?? 0;
	const counts = `(() => { const C = window.__cozyclay; return JSON.stringify({ objects: (C.objects ?? []).length, cast: (C.characters ?? []).length, plays: (C.characters ?? []).filter(c => c.sessionMotion?.frames > 0).length, frameCount: C.frameCount }); })()`;
	let last = null, since = Date.now();
	// settled: what the page holds and draws stood still for 3 s with the file's cast in it, or for 10 s whatever its
	// cast (a page that keeps fewer cast rows than the file is what the JS draws: recorded, not refused)
	await until("the document to settle", async () => { const now = (await S.ev(counts)) + "|" + (await S.ev(sceneSignature)); if (now !== last) { last = now; since = Date.now(); return false; } return Date.now() - since > (JSON.parse(now.split("|")[0]).cast === cast ? 3000 : 10_000); }, 180_000, 500);
	rec.page = JSON.parse(last.split("|")[0]); rec.signature = last.split("|")[1]; rec.open_ms = Date.now() - t0;
	if (rec.page.cast !== cast) rec.castDiffers = `the file holds ${cast} cast rows, the page ${rec.page.cast}`;
	// a file the page does not take whole (a partial save with no app, kind or stage: the page keeps the earlier
	// document's cast and timeline) is refused, so no reference picture shows another document
	const fileFrames = Math.max(1, Math.round(scene.shotDocument?.frameCount ?? 360));
	if (rec.page.frameCount !== fileFrames && rec.page.cast !== cast) throw new Error(`the page did not take the document: ${rec.castDiffers}, timeline ${rec.page.frameCount} frames against the file's ${fileFrames}`);
	const tmp = mkdtempSync(join(tmpdir(), "picture-oracle-frames-"));
	try {
		const finishes = [d.finish, ...(d.off && d.finish === "toon" ? ["off"] : [])];
		for (const finish of finishes) {
			const set = await S.ev(`JSON.stringify(window.__cozyFinish ? window.__cozyFinish(${JSON.stringify(finish)}) : null)`);
			await sleep(400);
			for (const frame of d.frames) {
				if (frame >= rec.page.frameCount) { rec.errors.push(`frame ${frame} outside the page's ${rec.page.frameCount}`); continue; }
				// the per-pass read-backs (32 MB a frame at 1920 x 1080) for the middle frame of a traced document only
				await S.ev(`window.__picture.arm({ trace: ${d.trace && finish === d.finish && frame === d.frames[Math.min(1, d.frames.length - 1)] ? "true" : "false"} })`);
				const t = Date.now();
				const png = capture(frame, tmp);
				const json = await bigString(S.ev, `window.__picture.finish()`);
				const parsed = JSON.parse(json);
				await fetchBlobs(S.ev, parsed.blobs);
				delete parsed.blobs;
				writeFileSync(join(dir, `${finish}-f${frame}.png`), readFileSync(png));
				writeFileSync(join(dir, `${finish}-f${frame}.scene.json`), JSON.stringify({ doc: d.id, frame, finish, look: d.look, setting: set, ...parsed }));
				rec.frames[`${finish}-f${frame}`] = { ms: Date.now() - t, calls: parsed.calls.length, dumps: parsed.dumps.length };
			}
		}
		await S.ev(`JSON.stringify(window.__cozyFinish ? window.__cozyFinish(${JSON.stringify(d.finish)}) : null)`);
		if (d.passes) {
			for (const frame of d.frames) {
				if (frame >= rec.page.frameCount) continue;
				await S.ev(`(window.__cozyclay.scrub(${frame}), 1)`);
				await sleep(1200);
				for (const kind of ["depth", "normal"]) {
					await S.ev(`window.__picture.arm({ trace: false })`);
					const url = await S.ev(`(() => { try { return window.__cozyclay.renderPass(${JSON.stringify(kind)}); } catch (e) { return 'error:' + String(e?.message ?? e).slice(0, 200); } })()`);
					const json = await bigString(S.ev, `window.__picture.finish()`);
					const parsed = JSON.parse(json); await fetchBlobs(S.ev, parsed.blobs); delete parsed.blobs;
					if (typeof url !== "string" || !url.startsWith("data:image/png")) { rec.errors.push(`pass ${kind} f${frame}: ${String(url).slice(0, 200)}`); continue; }
					writeFileSync(join(dir, `pass-${kind}-f${frame}.png`), Buffer.from(url.slice(url.indexOf(",") + 1), "base64"));
					writeFileSync(join(dir, `pass-${kind}-f${frame}.scene.json`), JSON.stringify({ doc: d.id, frame, pass: kind, look: d.look, ...parsed }));
				}
			}
		}
	} finally { rmSync(tmp, { recursive: true, force: true }); }
	rec.ok = rec.errors.length === 0; rec.ms = Date.now() - t0;
}

let failed = 0;
const looks = [...new Set(docs.map((d) => d.look))];
try {
	for (const look of looks) {
		const group = docs.filter((d) => d.look === look);
		let S = null;
		for (const d of group) {
			if (run.docs[d.id]?.ok && opt.resume !== "no") continue;
			try {
				if (!S) { S = await openStudio(look); run.renderer = S.renderer; run.three = S.installed.revision; save(); }
				await drawDoc(S, d);
			} catch (e) {
				failed++;
				run.docs[d.id] = { ...(run.docs[d.id] ?? {}), ok: false, error: String(e?.message ?? e).slice(0, 500), pageErrors: S?.log.slice(-5) };
				if (e.exit === 2) throw e;
				// a page that failed once is not trusted for the next document
				S?.cleanup(); S = null; await stopAll();
			}
			save();
			console.log(`${d.id} ${look} ${run.docs[d.id].ok ? "ok" : "FAILED"} ${run.docs[d.id].ms ?? ""}`);
		}
		S?.cleanup(); await stopAll();
	}
} catch (e) { run.error = String(e?.message ?? e); save(); await stopAll(); process.exit(e.exit ?? 1); }
run.ended = new Date().toISOString(); save();
await stopAll();
console.log(JSON.stringify({ docs: docs.length, failed, out: OUT }));
process.exit(failed ? 1 : 0);
