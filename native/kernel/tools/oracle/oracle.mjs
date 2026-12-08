#!/usr/bin/env node
// The whole-engine oracle of the motion engine (src/lowvis/engine-simple): builds every (def, spec) pair of a corpus with
// the JavaScript engine and writes, per pair, everything the engine gives back, so a port (native/kernel/crates/cc-motion)
// can be held to it pair by pair (compare.mjs).
//
//   node oracle.mjs <pairs.jsonl> <out dir> [--tree <dir>] [--balance] [--only <substring>] [--shard i/n] [--trace <dir> [--pool N]]
//
// pairs.jsonl: one JSON object a line, { id, def, spec }: def is the scene exactly as buildClip takes it (the motion
//   tool's def: moves, scales and assist set), spec the writer's spec. --tree: the repository whose engine runs (default:
//   the one this file is in). --balance: LOWVIS_BALANCE_ASSIST=1 (the balance assist on), else the switch is removed.
// Per pair k (its line number from 0, five digits) the out dir gets pairs/<k>.json and pairs/<k>.bin:
//   { id, clip, aux, checks, told: { air, legs, lines } } or { id, error, thrown } where
//   clip   = buildClip(structuredClone({ ...spec, demo: id }), def).clip as built (before serializeClip: full float32
//            tracks), aux = its aux, checks = checks.js checkClip(parsed, aux) and told = air-told.js airLines,
//            legs-told.js legLines, line-told.js lineLines (parsed, aux), parsed being JSON.parse(serializeClip(clip)),
//            as the motion tool (src/lowvis/pi/compile-tool.mjs) reads them;
//   error  = the message of what buildClip threw; thrown = its constructor name (an engine-simple Error's message is
//            text the writer reads: a port says the same words; a TypeError's is not).
// Values are written by js-value.mjs; a float32 or float64 array of 64 values or more is written to the .bin file
// (little endian, {"$":"f32","bin":[byte offset, count]}). out/index.json lists { k, id, frames, error? } per pair.
// Nothing timed is written: the same tree and corpus give the same bytes (timing is printed).
// --shard i/n: only the pairs k with k % n = i (runs side by side; their index.json files are joined by trace-select.mjs
// or by hand). --trace: module traces, see trace.mjs (--pool: recorded calls kept per function, default 40).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { encode } from "./js-value.mjs";

const argv = process.argv.slice(2), opt = (n, flag = false) => { const i = argv.indexOf(n); if (i < 0) return null; const v = flag ? true : argv[i + 1]; argv.splice(i, flag ? 1 : 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../..")), balance = opt("--balance", true), only = opt("--only"), traceDir = opt("--trace"), pool = Number(opt("--pool") ?? 40), shard = (opt("--shard") ?? "0/1").split("/").map(Number);
const [pairsFile, outDir] = argv;
if (!pairsFile || !outDir) { console.error("usage: node oracle.mjs <pairs.jsonl> <out dir> [--tree <dir>] [--balance] [--only <substring>] [--shard i/n] [--trace <dir> [--pool N]]"); process.exit(2); }
if (balance) process.env.LOWVIS_BALANCE_ASSIST = "1"; else delete process.env.LOWVIS_BALANCE_ASSIST;

const trace = traceDir ? await import("./trace.mjs") : null;
if (trace) trace.install({ engineDir: join(tree, "src/lowvis/engine-simple"), pool });
const m = p => import(pathToFileURL(join(tree, p)).href);
const [{ buildClip }, { serializeClip }, { checkClip }, { airLines }, { legLines }, { lineLines }] = await Promise.all(["engine.js", "../clip.js", "checks.js", "air-told.js", "legs-told.js", "line-told.js"].map(f => m(`src/lowvis/engine-simple/${f}`)));

if (trace) { // the engine's symbols (line-point.js LINES), so a traced value keyed by one reads back keyed by it
	const syms = {};
	for (const f of ["line-point.js"]) for (const v of Object.values(await m(`src/lowvis/engine-simple/${f}`))) if (typeof v === "symbol") syms[v.description] = v;
	trace.setSymbols(syms);
}
const pairs = readFileSync(pairsFile, "utf8").split("\n").filter(Boolean).map(l => JSON.parse(l));
mkdirSync(join(outDir, "pairs"), { recursive: true });
const index = [], t0 = performance.now();
for (let k = 0; k < pairs.length; k++) {
	const { id, def, spec } = pairs[k];
	if ((only && !id.includes(only)) || k % shard[1] !== shard[0]) continue;
	const name = String(k).padStart(5, "0"), chunks = []; let bytes = 0;
	const typed = (a, tag) => {
		if ((tag !== "f32" && tag !== "f64") || a.length < 64) return undefined;
		const b = Buffer.from(a.buffer, a.byteOffset, a.byteLength), at = bytes; chunks.push(Buffer.from(b)); bytes += b.length;
		return { $: tag, bin: [at, a.length] };
	};
	let out;
	trace?.pairStart(k, def.frames);
	try {
		const { clip, aux } = buildClip(structuredClone({ ...spec, demo: id }), structuredClone(def));
		const rec = { clip: encode(clip, { typed }), aux: encode(aux, { typed }) }; // encoded before anything reads them
		trace?.pause(true);
		let parsed; try { parsed = JSON.parse(serializeClip(clip)); } finally { trace?.pause(false); }
		out = { id, ...rec, checks: encode(checkClip(parsed, aux)), told: { air: airLines(parsed, aux), legs: legLines(parsed, aux), lines: lineLines(parsed, aux) } };
		index.push({ k: name, id, frames: clip.frameCount });
	} catch (e) {
		if (process.env.TRACE_DEBUG) console.error(e.stack);
		out = { id, error: String(e?.message ?? e), thrown: e?.constructor?.name ?? typeof e };
		index.push({ k: name, id, frames: def.frames, error: out.error.slice(0, 200) });
	}
	trace?.pairEnd();
	writeFileSync(join(outDir, "pairs", `${name}.json`), JSON.stringify(out));
	writeFileSync(join(outDir, "pairs", `${name}.bin`), Buffer.concat(chunks));
	if ((k + 1) % 100 === 0) process.stderr.write(`${k + 1}/${pairs.length} ${Math.round(performance.now() - t0)} ms\n`);
}
writeFileSync(join(outDir, "index.json"), JSON.stringify(index, null, 1));
if (trace) trace.finish(traceDir);
console.log(JSON.stringify({ pairs: index.length, errors: index.filter(r => r.error).length, ms: Math.round(performance.now() - t0) }));
