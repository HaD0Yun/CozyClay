#!/usr/bin/env node
// The module traces of a run against the selected traces of another, without selecting the run's own: every sample of
// the run's dumps (raw/*.jsonl.gz) whose inputs (arguments, binaries by content, random ids by first appearance) equal
// those of a selected sample of the same function must give the same outputs (result or throw, arguments after, the
// results of its traced calls). Writes nothing; prints per function matched / same and the first difference.
// Usage: node compare-raw.mjs <traces a> <run b> [--report <file>] [--no-subs]
import { readdirSync, readFileSync, writeFileSync, createReadStream, existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { createGunzip } from "node:zlib";
import { join } from "node:path";
import { same, canonicalIds } from "./compare.mjs";

const [tracesA, runB] = process.argv.slice(2).filter(a => !a.startsWith("--"));
const reportFile = process.argv.includes("--report") ? process.argv[process.argv.indexOf("--report") + 1] : null;
// --no-subs: leave out the recorded calls a sample made (a cache of the page, warm on one run and cold on the other,
// changes how many calls a function makes, not what it answers)
const withSubs = !process.argv.includes("--no-subs");
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(join(dir, e.name)) : e.name.endsWith(".json") && e.name !== "index.json" ? [join(dir, e.name)] : []);
const resolveBins = (u, bins) => JSON.parse(JSON.stringify(u), (k, v) => (v && typeof v === "object" && (v.$ === "bin" || v.$ === "str") ? { $: v.$, n: v.n, data: bins.get ? bins.get(v.id) ?? null : bins[v.id] ?? null } : v));
const binData = (b) => (b ? (b.b64 ?? b.text ?? null) : null);
// A: function -> Map(input key -> outputs)
const A = new Map();
for (const file of walk(tracesA)) {
	const t = JSON.parse(readFileSync(file, "utf8")), key = `${t.module}#${t.function}`, m = new Map();
	const bins = Object.fromEntries(Object.entries(t.bins).map(([id, b]) => [id, binData(b)]));
	for (const s of t.samples) m.set(JSON.stringify(canonicalIds(resolveBins(s.args, bins))), { source: s.source, out: canonicalIds(resolveBins({ ret: s.ret, thrown: s.thrown, after: s.after, ...(withSubs ? { subs: s.subs } : {}) }, bins)) });
	A.set(key, m);
}
const rows = new Map();
for (const name of readdirSync(join(runB, "raw")).filter(n => n.endsWith(".jsonl.gz")).sort()) {
	const lines = () => createInterface({ input: createReadStream(join(runB, "raw", name)).pipe(createGunzip()), crlfDelay: Infinity });
	const bins = new Map();
	for await (const line of lines()) if (line.startsWith('{"bin"')) { const b = JSON.parse(line); bins.set(b.bin, binData(b)); }
	for await (const line of lines()) {
		if (!line.startsWith('{"sample"')) continue;
		const fn = /"fn":"([^"]+)"/.exec(line)[1], a = A.get(fn);
		if (!a) continue;
		const { sample } = JSON.parse(line);
		const hit = a.get(JSON.stringify(canonicalIds(resolveBins(sample.args, bins))));
		const row = rows.get(fn) ?? { fn, seen: 0, matched: 0, same: 0, first: null };
		row.seen++;
		if (hit) {
			row.matched++;
			const d = same(hit.out, canonicalIds(resolveBins({ ret: sample.ret, thrown: sample.thrown, after: sample.after, ...(withSubs ? { subs: sample.subs } : {}) }, bins)), hit.source);
			if (d) row.first ??= d; else row.same++;
		}
		rows.set(fn, row);
	}
}
const list = [...rows.values()].sort((x, y) => x.fn.localeCompare(y.fn));
const summary = { functions: list.length, samplesSeen: list.reduce((n, r) => n + r.seen, 0), matched: list.reduce((n, r) => n + r.matched, 0), same: list.reduce((n, r) => n + r.same, 0), functionsWithAMatch: list.filter(r => r.matched).length, functionsDiffer: list.filter(r => r.matched > r.same).length };
if (reportFile) writeFileSync(reportFile, JSON.stringify({ summary, rows: list }, null, 1));
console.log(JSON.stringify(summary));
for (const r of list.filter(r => r.matched > r.same)) console.log(JSON.stringify(r).slice(0, 400));
