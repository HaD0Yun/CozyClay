#!/usr/bin/env node
// The told traces a port is checked with, from the pools the told oracles wrote (--trace, one folder per shard):
// per function at most --most samples (default 16), taken round robin over the sequences or pairs they came from, so
// they spread over the corpus. Writes <out>/<folder>/<module>/<function>.json { module, fn, samples } (the form
// cc_motion::trace reads; module = the told key, "pi/measure") and <out>/summary.json, and prints a count per module.
//   node select.mjs <out traces dir> <pool dir>... [--most 16]
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2), opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const MOST = Number(opt("--most") ?? 16);
const [out, ...pools] = argv;
if (!out || !pools.length) { console.error("usage: node select.mjs <out traces dir> <pool dir>... [--most 16]"); process.exit(2); }
const byFn = new Map(), stats = new Map();
for (const dir of pools) {
	const pool = join(dir, "pool");
	for (const folder of readdirSync(pool, { withFileTypes: true }).filter(d => d.isDirectory())) for (const f of readdirSync(join(pool, folder.name)).filter(f => f.endsWith(".jsonl"))) {
		const fn = `${folder.name}/${f.slice(0, -6)}`;
		const lines = readFileSync(join(pool, folder.name, f), "utf8").split("\n").filter(Boolean);
		(byFn.get(fn) ?? byFn.set(fn, []).get(fn)).push(...lines);
	}
	const sum = join(pool, "summary.json");
	if (existsSync(sum)) for (const r of JSON.parse(readFileSync(sum, "utf8"))) { const s = stats.get(r.fn) ?? { calls: 0, pooled: 0, unreplayed: 0, unslim: 0, tooBig: 0 }; for (const k of Object.keys(s)) s[k] += r[k] ?? 0; stats.set(r.fn, s); }
}
const summary = [];
for (const [fn, lines] of [...byFn].sort()) {
	const at = fn.lastIndexOf("."), module = fn.slice(0, at), name = fn.slice(at + 1);
	const groups = new Map();
	for (const l of lines) { const p = JSON.parse(l).pair; (groups.get(p) ?? groups.set(p, []).get(p)).push(l); }
	const chosen = [], lists = [...groups.values()];
	for (let i = 0; chosen.length < MOST && lists.some(g => g.length > i); i++) for (const g of lists) if (g[i] && chosen.length < MOST) chosen.push(g[i]);
	mkdirSync(join(out, module), { recursive: true });
	writeFileSync(join(out, module, `${name}.json`), `{"module":${JSON.stringify(module)},"fn":${JSON.stringify(name)},"samples":[${chosen.join(",")}]}`);
	summary.push({ fn, samples: chosen.length, pairs: groups.size, ...(stats.get(fn) ?? {}) });
}
for (const [fn, s] of stats) if (!byFn.has(fn)) summary.push({ fn, samples: 0, pairs: 0, ...s });
summary.sort((a, b) => (a.fn < b.fn ? -1 : 1));
writeFileSync(join(out, "summary.json"), JSON.stringify(summary, null, 1));
const mods = new Map(); for (const r of summary) { const m = r.fn.slice(0, r.fn.lastIndexOf(".")), e = mods.get(m) ?? { fns: 0, traced: 0, samples: 0 }; e.fns++; if (r.samples) e.traced++; e.samples += r.samples; mods.set(m, e); }
for (const [m, e] of [...mods].sort()) console.log(`${m}: ${e.traced} of ${e.fns} functions traced, ${e.samples} samples`);
console.log(JSON.stringify({ functions: summary.length, traced: summary.filter(r => r.samples).length, samples: summary.reduce((a, r) => a + r.samples, 0) }));
