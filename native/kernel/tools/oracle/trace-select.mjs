#!/usr/bin/env node
// Chooses the module traces a port is checked with, from the pools oracle.mjs --trace wrote (one or more shards).
//   node trace-select.mjs <out traces dir> <coverage dir> <pool dir>... [--tree <dir>] [--most 40] [--least 16]
// coverage dir: NODE_V8_COVERAGE of plain oracle runs over the whole corpus (shards: one file each), run with
// node --no-opt --no-maglev (optimized code loses block counts): the branches the corpus reaches.
// For every exported function (a function another module re-exports is taken once, under the module that declares it;
// the ORCHESTRATORS of trace.mjs are left to the whole-engine oracle) every pooled call is replayed alone in this fresh
// process, from its slim inputs, its recorded state and the recorded answers of the functions it was given: a call whose
// replay does not give its recorded result and writes is dropped (counted). Each replay's block coverage of the function
// (the JS engine's precise coverage, the function's own blocks and those of the functions written inside it) picks the calls: first
// greedily the calls that add blocks, then calls of other pairs up to --least, at most --most.
// Writes <out>/<module>/<function>.json { module, fn, params, samples, coverage } and <out>/summary.json, and prints a table.
// A sample: { pair, frames, balance, in: { args, state? }, out | threw, writes: [{ path, value } | { path, deleted }],
// calls: [[{ args, out }, ...] per given function], reads } (values in js-value.mjs forms; paths "/args/<i>/...").
import { spawnSync } from "node:child_process";
import { register } from "node:module";
import { Session } from "node:inspector/promises";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { decode, encode } from "./js-value.mjs";
import { ORCHESTRATORS, SKIP, SYMBOLS, answers, nodeAt, setSymbols } from "./trace.mjs";

// optimized code loses a hot function's block counts: the replays run with --no-opt --no-maglev
if (!process.execArgv.includes("--no-opt")) process.exit(spawnSync(process.execPath, ["--no-opt", "--no-maglev", ...process.execArgv, ...process.argv.slice(1)], { stdio: "inherit" }).status ?? 1);
const argv = process.argv.slice(2), opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../..")), MOST = Number(opt("--most") ?? 40), LEAST = Number(opt("--least") ?? 16);
const [outDir, covDir, ...pools] = argv;
if (!outDir || !covDir || !pools.length) { console.error("usage: node trace-select.mjs <out traces dir> <coverage dir> <pool dir>... [--tree <dir>] [--most 40] [--least 16]"); process.exit(2); }
const engineDir = join(tree, "src/lowvis/engine-simple"), engineUrl = pathToFileURL(engineDir).href + "/";
register("./trace-hooks.mjs", import.meta.url, { data: { engineDir, tracer: null, kinds: {}, plain: true } });

// coverage on before the modules load: a function compiled before it has no block counters
const session = new Session(); session.connect();
await session.post("Profiler.enable"); await session.post("Profiler.startPreciseCoverage", { callCount: true, detailed: true });
const files = readdirSync(engineDir).filter(f => f.endsWith(".js")).sort(), NS = {}, SRC = {};
for (const f of files) { const m = f.slice(0, -3); NS[m] = await import(`${engineUrl}${f}`); SRC[m] = readFileSync(join(engineDir, f), "utf8"); }
for (const ns of Object.values(NS)) for (const v of Object.values(ns)) if (typeof v === "symbol") setSymbols({ [v.description]: v });
// the module that declares each exported function, and its parameter names
const declares = (m, n) => new RegExp(`(^|\\n)export (async )?function ${n}\\(|(^|\\n)export const ${n} =|(^|\\n)export const [^\\n]*\\b${n} = `).test(SRC[m]);
// a function's parameter names (top-level commas; a destructured one as written, "{ a, b }"; a default left out)
const split = text => { const out = []; let depth = 0, cur = ""; for (const ch of text) { if ("([{".includes(ch)) depth++; if (")]}".includes(ch)) depth--; if (ch === "," && depth === 0) { out.push(cur); cur = ""; } else cur += ch; } if (cur.trim()) out.push(cur); return out.map(p => p.trim()).filter(Boolean).map(p => (p.startsWith("{") ? p.replace(/\s+/g, " ") : p.replace(/\s*=.*$/s, ""))); };
const paramsOf = (m, n) => { const r = new RegExp(`export (?:async )?function ${n}\\(|export const ${n} = (?:\\(|([A-Za-z_$][\\w$]*) =>)`).exec(SRC[m]); if (!r) return null; if (r[1]) return [r[1]]; let depth = 1, i = r.index + r[0].length, start = i; for (; i < SRC[m].length && depth; i++) { if (SRC[m][i] === "(") depth++; if (SRC[m][i] === ")") depth--; } return split(SRC[m].slice(start, i - 1)); };

// the corpus's block counts: one coverage file per process (shards), each url -> its functions
const corpusFiles = readdirSync(covDir).filter(f => f.endsWith(".json")).map(f => new Map(JSON.parse(readFileSync(join(covDir, f), "utf8")).result.filter(r => r.url.startsWith(engineUrl)).map(r => [r.url.split("?")[0], r.functions])));
const own = (fns, name) => fns.find(fn => fn.functionName === name && fn.isBlockCoverage);
const blocksOf = (fns, outer) => fns.filter(fn => fn.ranges[0].startOffset >= outer.startOffset && fn.ranges[0].endOffset <= outer.endOffset).flatMap(fn => fn.ranges);
const reached = (ranges, at) => { let best = null; for (const r of ranges) if (r.startOffset <= at && at < r.endOffset && (!best || r.endOffset - r.startOffset <= best.endOffset - best.startOffset)) best = r; return best ? best.count > 0 : false; };


const strip = j => String(JSON.stringify(j, (k, v) => (v && v.$ === "fn" ? { $: "fn" } : v)));
const STATE = { "hand-hold": true, "line-memo": true };
function replay(m, fn, sample) {
	const R = NS[m], at = new Map(), dec = decode(sample.in, { symbols: SYMBOLS, fn: answers(sample.calls, p => at.get(p)), at });
	const st = STATE[m] ? R.__state.get() : null, saved = st ? { ...st } : null;
	let out, threw = null;
	try { if (st) R.__state.set(dec.state ?? {}); try { out = fn(...dec.args); } catch (e) { threw = e; } } finally { if (st) R.__state.set(saved); }
	if (!!threw !== !!sample.threw) return false;
	if (threw) return String(threw?.message ?? threw) === sample.threw.message;
	const got = encode({ args: dec.args, out }, { fn: () => ({}) });
	if (strip(got.out) !== strip(sample.out)) return false;
	return sample.writes.every(x => { const v = nodeAt(got, x.path); return x.deleted ? v === SKIP : v !== SKIP && strip(v) === strip(x.value); });
}

mkdirSync(outDir, { recursive: true });
const summary = [];
for (const m of Object.keys(NS)) for (const [name, fn] of Object.entries(NS[m])) {
	if (typeof fn !== "function" || !declares(m, name)) continue;
	const key = `${m}.${name}`, row = { fn: key, params: paramsOf(m, name), pooled: 0, replayed: 0, selected: 0, blocks: null, corpus: null, traced: null };
	summary.push(row);
	if (ORCHESTRATORS.has(key)) { row.note = "whole build: checked by the whole-engine oracle"; continue; }
	const pool = pools.flatMap(d => { const f = join(d, "pool", `${key}.jsonl`); return existsSync(f) ? readFileSync(f, "utf8").split("\n").filter(Boolean) : []; });
	row.pooled = pool.length;
	const url = `${engineUrl}${m}.js`;
	const perFile = corpusFiles.map(cf => { const fns = cf.get(url) ?? [], outer = own(fns, name)?.ranges[0]; return outer ? blocksOf(fns, outer) : null; }).filter(Boolean);
	const universe = [...new Set(perFile.flatMap(rs => rs.map(r => r.startOffset)))].sort((a, b) => a - b);
	row.blocks = universe.length; row.corpus = universe.filter(b => perFile.some(rs => reached(rs, b))).length;
	const cands = [];
	for (const text of pool) {
		const sample = JSON.parse(text);
		await session.post("Profiler.takePreciseCoverage"); // resets the counts
		const ok = replay(m, fn, sample);
		const { result } = await session.post("Profiler.takePreciseCoverage");
		if (!ok) continue;
		const fns = result.find(r => r.url.split("?")[0] === url)?.functions ?? [], o = own(fns, name)?.ranges[0];
		const mine = o ? blocksOf(fns, o) : [];
		cands.push({ sample, text, blocks: new Set(universe.filter(b => reached(mine, b))) });
	}
	row.replayed = cands.length;
	// greedy: the call that adds the most blocks, smaller first on a tie; then other pairs up to LEAST
	const chosen = [], have = new Set();
	while (chosen.length < MOST) {
		let best = null, gain = 0;
		for (const c of cands) { if (chosen.includes(c)) continue; let g = 0; for (const b of c.blocks) if (!have.has(b)) g++; if (g > gain || (g === gain && g > 0 && c.text.length < best.text.length)) { best = c; gain = g; } }
		if (!best) break;
		chosen.push(best); for (const b of best.blocks) have.add(b);
	}
	const pairs = new Set(chosen.map(c => c.sample.pair));
	for (const c of [...cands].sort((a, b) => a.text.length - b.text.length)) { if (chosen.length >= Math.max(LEAST, chosen.length) && chosen.length >= LEAST) break; if (!chosen.includes(c) && !pairs.has(c.sample.pair)) { chosen.push(c); pairs.add(c.sample.pair); } }
	for (const c of [...cands].sort((a, b) => a.text.length - b.text.length)) { if (chosen.length >= LEAST) break; if (!chosen.includes(c)) chosen.push(c); }
	row.selected = chosen.length; row.traced = universe.filter(b => have.has(b) || chosen.some(c => c.blocks.has(b))).length;
	if (!chosen.length) continue;
	mkdirSync(join(outDir, m), { recursive: true });
	writeFileSync(join(outDir, m, `${name}.json`), JSON.stringify({ module: m, fn: name, params: row.params, coverage: { blocks: row.blocks, corpus: row.corpus, traced: row.traced }, samples: chosen.map(c => c.sample) }));
}
writeFileSync(join(outDir, "summary.json"), JSON.stringify(summary, null, 1));
const pad = (v, n) => String(v ?? "-").padStart(n);
console.log(`${"function".padEnd(34)} pooled replayed selected  blocks corpus traced`);
for (const r of summary) console.log(`${r.fn.padEnd(34)} ${pad(r.pooled, 6)} ${pad(r.replayed, 8)} ${pad(r.selected, 8)} ${pad(r.blocks, 7)} ${pad(r.corpus, 6)} ${pad(r.traced, 6)}${r.note ? `  ${r.note}` : ""}`);
