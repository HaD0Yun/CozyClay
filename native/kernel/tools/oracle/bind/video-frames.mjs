#!/usr/bin/env node
// The kernel's stills of the picture corpus, named as the JS reference run names its frames (run-js.mjs), so
// compare.mjs and sheet.mjs read the two runs side by side (PORT-BIND.md, lane bind-video).
//   node video-frames.mjs --corpus <picture corpus> --out <dir> [--kernel <cozykernel>] [--tree <dir>] [--only id,id] [--limit n]
// A file whose shot document is older than the kernel reads (version 8) is first read by the Studio's own shot
// reader (src/shot-authoring.js of --tree, default this tree), as the page does when it opens the file; the run says
// which documents were so read.
// One `cozykernel serve` per figure look holds the GPU device for that look's documents (the look the plan says the JS
// reference was launched with, handed to the kernel as the Studio's launch value COZYCLAY_FIGURE, as run-js.mjs starts
// one Studio per look; `--look <name>` draws every document in that one look instead); per document of plan.json it
// opens the file and asks
// `frames { from: f, to: f, view: "shot", width: 1920, height: 1080, toon }` for every planned frame of every finish
// the JS drew (`<finish>` of the plan, and `off`, the Studio's toon look switched off, where the plan asks for it).
// A frame no shot owns is drawn through the timeline view (the shot camera of the page opened on the document), and said so.
// Writes <out>/<doc>/<finish>-f<frame>.png and <out>/run.json (per frame: ms, view, error). Exit 0 when every frame
// was drawn, 1 when some were not.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.corpus || !opt.out) { console.error("usage: node video-frames.mjs --corpus <dir> --out <dir> [--kernel <cozykernel>] [--tree <dir>] [--only id,id] [--limit n] [--look name]"); process.exit(2); }
const HERE = dirname(fileURLToPath(import.meta.url));
const KERNEL = resolve(opt.kernel ?? join(HERE, "../../../target/release/cozykernel"));
const CORPUS = resolve(opt.corpus), OUT = resolve(opt.out), TREE = resolve(opt.tree ?? join(HERE, "../../../../.."));
const { readShotAuthoringDocument, createShotAuthoringDocument } = await import(join(TREE, "src/shot-authoring.js"));
/** The project file as the page holds it after opening: each scene's shot document read by the Studio's shot reader. */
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
let docs = plan.docs;
if (opt.only) { const only = new Set(opt.only.split(",")); docs = docs.filter((d) => only.has(d.id)); }
if (opt.limit) docs = docs.slice(0, Number(opt.limit));
mkdirSync(OUT, { recursive: true });

/** A `cozykernel serve` launched with the figure look `look` (its COZYCLAY_FIGURE; "" when the plan names none). */
function serve(look) {
	const env = { ...process.env };
	if (look) env.COZYCLAY_FIGURE = look; else delete env.COZYCLAY_FIGURE;
	const child = spawn(KERNEL, ["serve"], { stdio: ["pipe", "pipe", "inherit"], env });
	const waiting = new Map(); let next = 1, buffer = "";
	child.stdout.setEncoding("utf8");
	child.stdout.on("data", (chunk) => {
		buffer += chunk;
		for (let at = buffer.indexOf("\n"); at !== -1; at = buffer.indexOf("\n")) {
			const line = buffer.slice(0, at); buffer = buffer.slice(at + 1);
			if (!line.trim()) continue;
			const r = JSON.parse(line), p = waiting.get(r.id); if (!p) continue; waiting.delete(r.id); p(r);
		}
	});
	child.on("exit", (code) => { for (const p of waiting.values()) p({ ok: false, error: { code: "KERNEL_GONE", message: `the kernel ended (${code})` } }); waiting.clear(); });
	const call = (method, session, params) => new Promise((done) => { const id = next++; waiting.set(id, done); child.stdin.write(JSON.stringify({ id, method, session, params }) + "\n"); });
	return { child, call };
}
const lookOf = (d) => opt.look ?? d.look ?? "";
// the documents of one look in a row, so one kernel (one GPU device) is open at a time
docs = Object.values(Object.groupBy(docs, lookOf)).flat();
const kernels = new Map();
const kernelFor = (look) => { if (!kernels.has(look)) kernels.set(look, serve(look)); return kernels.get(look); };

const run = { kernel: KERNEL, started: new Date().toISOString(), version: (await kernelFor(lookOf(docs[0] ?? {})).call("version", null, {})).result, docs: {} };
const tmp = mkdtempSync(join(tmpdir(), "video-frames-"));
let drawn = 0, failed = 0;
const t0 = Date.now();
for (const d of docs) {
	const look = lookOf(d), { call } = kernelFor(look);
	const rec = run.docs[d.id] = { look, frames: {} };
	const { doc, read } = asOpened(readFileSync(join(CORPUS, "docs", `${d.id}.json`), "utf8"));
	if (read) rec.shotDocumentRead = read;
	const opened = await call("open", d.id, { document: doc });
	if (!opened.ok) { rec.error = opened.error; failed += d.frames.length * (d.off && d.finish === "toon" ? 2 : 1); continue; }
	mkdirSync(join(OUT, d.id), { recursive: true });
	for (const finish of [d.finish, ...(d.off && d.finish === "toon" ? ["off"] : [])]) {
		for (const f of d.frames) {
			const name = `${finish}-f${f}`, t = Date.now();
			let view = "shot";
			let r = await call("frames", d.id, { from: f, to: f, view, width: 1920, height: 1080, toon: finish !== "off", dir: tmp });
			if (!r.ok && r.error?.code === "NOT_FOUND") { view = "timeline"; r = await call("frames", d.id, { from: f, to: f, view, width: 1920, height: 1080, toon: finish !== "off", dir: tmp }); }
			rec.frames[name] = { ms: Date.now() - t, view, ...(r.ok ? { renderer: r.result.renderer ?? null } : { error: r.error }) };
			if (!r.ok) { failed++; continue; }
			renameSync(r.result.files[0], join(OUT, d.id, `${name}.png`));
			drawn++;
		}
	}
	await call("close", d.id, {});
	process.stdout.write(`${d.id} ${look} ${Object.keys(rec.frames).length}\n`);
	// a look's kernel ends after its last document, so no more than one GPU device stays open at a time
	if (!docs.slice(docs.indexOf(d) + 1).some((e) => lookOf(e) === look)) { kernelFor(look).child.stdin.end(); kernels.delete(look); }
}
run.ms = Date.now() - t0; run.drawn = drawn; run.failed = failed;
writeFileSync(join(OUT, "run.json"), JSON.stringify(run, null, "\t"));
for (const k of kernels.values()) k.child.stdin.end();
rmSync(tmp, { recursive: true, force: true });
console.log(JSON.stringify({ docs: docs.length, drawn, failed, ms: run.ms, out: OUT }));
process.exit(failed ? 1 : 0);
