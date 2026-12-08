#!/usr/bin/env node
// The told oracle of the writer's motion tool: runs the JS original (src/lowvis/pi/compile-tool.mjs createCompileTool
// and every module it calls) over recorded call sequences and writes each call's answer, so a port (crate cc-told) can
// be held to it call by call (compare.mjs).
//
//   node oracle-compile.mjs <sequences.jsonl | pairs.jsonl> <out dir> [--tree <dir>] [--shard i/n] [--only <substring>]
//                           [--images] [--trace <dir> [--trace-every N] [--pool N] [--traced-only]]
//
// Input lines: extract.mjs sequences { id, variant, off, body, calls: [{ scene?, spec?, edit?, look?, report?, missing?,
// install? }] }, or motion oracle pairs { id, variant, off, def, spec } (one call: the def as the scene, with the block
// look, so the def is built as it is). The look of a sequence: body 0.943 or 0.81 (a cube look's body, now or before
// 2026-11-23) -> "cube"; none -> the block look (a look of the rig's own body). No Studio shapes are given (the record
// holds only their ids), no kept motion (extract.mjs leaves such runs out), bodies {}.
// Per sequence k (five digits) out/seq/<k>.json: { id, figure, calls: [answer] } where an answer is the call's result
// less what is timed or a path of this machine: { status, error?, text, edit?, kept, reused?, rows, told, shown,
// unchanged, sinceKept, unlisted, parts, report?, hushed, scene, spec, clip: { sha256, bytes } | null (the clip file the
// call left), images: [{ width, height, rgba: sha256 of the decoded pixels, png: file name }] }; the PNG files go to
// out/img/ with --images. A call that throws in JS: { threw: message, name }. out/index.json: { k, id, calls, statuses }.
// The answer's text holds one wall time, the build's ms in its first line ("build 12.3 ms"): compare.mjs masks it; the
// clip file's sha256 is taken with its stats.buildMs written as 0.
// --trace <dir>: module traces of the told modules (trace-told.mjs), pools in <dir>/pool, of every --trace-every'th
// sequence (--traced-only: only those are run). A traced run's outputs are not the oracle's: a trace replays recorded
// calls, which may change a module's state; the oracle's outputs come from a run without --trace.
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, basename } from "node:path";
import { pathToFileURL } from "node:url";
import { encode } from "../js-value.mjs";
import { decodePng } from "./png.mjs";

const argv = process.argv.slice(2), opt = (n, flag = false) => { const i = argv.indexOf(n); if (i < 0) return null; const v = flag ? true : argv[i + 1]; argv.splice(i, flag ? 1 : 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../../..")), only = opt("--only"), images = opt("--images", true), traceDir = opt("--trace"), traceEvery = Number(opt("--trace-every") ?? 1), tracedOnly = opt("--traced-only", true), tracePool = Number(opt("--pool") ?? 16), shard = (opt("--shard") ?? "0/1").split("/").map(Number);
const [inFile, outDir] = argv;
if (!inFile || !outDir) { console.error("usage: node oracle-compile.mjs <sequences.jsonl> <out dir> [--tree <dir>] [--shard i/n] [--only s] [--images] [--trace <dir> [--trace-every N] [--pool N] [--traced-only]]"); process.exit(2); }
delete process.env.LOWVIS_BALANCE_ASSIST; delete process.env.COZYCLAY_FIGURE; delete process.env.COZYCLAY_MOTION_ENGINE;
const scratch = mkdtempSync(join(tmpdir(), "told-compile-"));
process.env.COZYCLAY_CONFIG_DIR = scratch;

const trace = traceDir ? await (await import("./trace-told.mjs")).installTold({ tree, pool: tracePool }) : null;
const { createCompileTool } = await import(pathToFileURL(join(tree, "src/lowvis/pi/compile-tool.mjs")).href);

const sha = b => createHash("sha256").update(b).digest("hex");
// the clip file with its one wall time (stats.buildMs) as 0
const timeless = b => Buffer.from(b.toString("utf8").replace(/"buildMs":[-0-9.e+]+/, "\"buildMs\":0"));
const figureOf = body => (body === 0.943 || body === 0.81 ? "cube" : null);
const rows = readFileSync(inFile, "utf8").split("\n").filter(Boolean).map(l => JSON.parse(l));
const seqs = rows.map(r => (r.def ? { id: `pair:${r.id}`, variant: r.variant ?? "base", off: r.off ?? [], figure: null, calls: [{ scene: r.def, spec: r.spec }] } : { id: r.id, variant: r.variant, off: r.off, figure: figureOf(r.body), calls: r.calls }));
mkdirSync(join(outDir, "seq"), { recursive: true });
if (images) mkdirSync(join(outDir, "img"), { recursive: true });
const TIMED = new Set(["buildMs", "renderMs", "measureMs", "drawMs", "tellMs", "encodeMs", "ms", "baseline", "images", "files", "n"]);
const index = [], t0 = performance.now();
for (let k = 0; k < seqs.length; k++) {
	const s = seqs[k];
	if ((only && !s.id.includes(only)) || k % shard[1] !== shard[0] || (tracedOnly && k % traceEvery !== 0)) continue;
	const name = String(k).padStart(5, "0"), dir = join(scratch, name);
	if (k % traceEvery === 0) trace?.pairStart(k, 0);
	const tool = createCompileTool({ name: `seq-${name}`, outDir: dir, clipFile: join(dir, "clip.json"), variant: s.variant, off: s.off, bodies: {}, figure: s.figure, shapes: null });
	const answers = [];
	for (let n = 0; n < s.calls.length; n++) {
		const clipFile = join(dir, "clip.json"), before = existsSync(clipFile) ? readFileSync(clipFile) : null;
		let r;
		try { r = tool.call(structuredClone(s.calls[n])); }
		catch (e) { answers.push({ threw: String(e?.message ?? e), name: e?.constructor?.name ?? typeof e }); continue; }
		trace?.pause(true);
		try {
			const out = {};
			for (const [key, v] of Object.entries(r)) if (!TIMED.has(key)) out[key] = encode(v);
			const after = existsSync(clipFile) ? readFileSync(clipFile) : null;
			out.clip = after && (!before || !after.equals(before)) ? { sha256: sha(timeless(after)), bytes: timeless(after).length } : after ? "unchanged" : null;
			out.images = r.images.map((img, i) => {
				const png = Buffer.from(img.data, "base64"), d = decodePng(png), file = `${name}-${n}-${i}.png`;
				if (images) writeFileSync(join(outDir, "img", file), png);
				return { width: d.width, height: d.height, rgba: sha(d.rgba), png: file };
			});
			out.files = (r.files ?? []).map(f => basename(f));
			answers.push(out);
		} finally { trace?.pause(false); }
	}
	trace?.pairEnd();
	writeFileSync(join(outDir, "seq", `${name}.json`), JSON.stringify({ id: s.id, figure: s.figure, variant: s.variant, off: s.off, calls: answers }));
	index.push({ k: name, id: s.id, calls: answers.length, statuses: answers.map(a => a.status ?? `threw`) });
	if (index.length % 100 === 0) process.stderr.write(`${index.length} sequences ${Math.round(performance.now() - t0)} ms\n`);
}
writeFileSync(join(outDir, "index.json"), JSON.stringify(index, null, 1));
if (trace) (await import("./trace-told.mjs")).finishTold(trace, traceDir);
const count = {}; for (const r of index) for (const s of r.statuses) count[s] = (count[s] ?? 0) + 1;
console.log(JSON.stringify({ sequences: index.length, calls: index.reduce((a, r) => a + r.calls, 0), statuses: count, ms: Math.round(performance.now() - t0) }));
