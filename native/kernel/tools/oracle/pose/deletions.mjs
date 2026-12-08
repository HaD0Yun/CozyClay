#!/usr/bin/env node
// The deletion list of src/motion3 for the pose group: every motion3 module the pose runs did not reach from pose
// editing, loading or playing (reach.mjs), with what still imports it from outside src/motion3, and the module
// closure each outside importer holds alive (a motion3 module can go once no outside importer reaches it).
// Usage: node deletions.mjs <repo root> <reach.json> <out.json> [--text out.txt]
// An importer outside src is named "../<path from the repo root>".
import { readFileSync, writeFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const [rootArg, reachFile, outFile] = process.argv.slice(2).filter(a => !a.startsWith("--"));
const textOut = process.argv.includes("--text") ? process.argv[process.argv.indexOf("--text") + 1] : null;
const src = join(resolve(rootArg), "src");
const reach = JSON.parse(readFileSync(reachFile, "utf8"));
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]);
// importers: src, and the Node side of the tree (mcp/, bin/, tools/, workers/: a dev server route or a tool keeps a
// module as surely as a page module does); tests go with what they test
const repo = resolve(rootArg);
const files = [src, ...["mcp", "bin", "tools", "workers"].map(d => join(repo, d)).filter(existsSync)].flatMap(walk).filter(f => /\.(m?js|jsx)$/.test(f) && !f.includes("/node_modules/"));
const resolveImport = (from, spec) => {
	if (!spec.startsWith(".")) return null;
	const base = resolve(dirname(from), spec);
	for (const c of [base, `${base}.js`, `${base}.jsx`, `${base}.mjs`, join(base, "index.js")]) if (existsSync(c) && statSync(c).isFile()) return c;
	return null;
};
const deps = new Map();
for (const f of files) {
	const text = readFileSync(f, "utf8"), out = [];
	for (const m of text.matchAll(/(?:import|export)\s[^"'`;]*?from\s*["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)|^import\s+["']([^"']+)["']|new URL\(\s*["']([^"']+)["']\s*,\s*import\.meta\.url/gm)) {
		const t = resolveImport(f, m[1] ?? m[2] ?? m[3] ?? m[4]);
		if (t && t.startsWith(src)) out.push(relative(src, t));
	}
	deps.set(f.startsWith(src + "/") ? relative(src, f) : `../${relative(repo, f)}`, [...new Set(out)]);
}
const isM3 = r => r.startsWith("motion3/");
const reached = new Set(reach.rows.filter(r => r.owner === "motion3" && r.status === "reached from pose").map(r => r.module));
const statusOf = new Map(reach.rows.map(r => [r.module, r.status]));
// for each outside importer, the motion3 closure it keeps (following motion3 -> motion3 imports)
const closureFrom = (start) => { const seen = new Set(), q = [start]; while (q.length) { const m = q.shift(); for (const d of deps.get(m) ?? []) if (isM3(d) && !seen.has(d)) { seen.add(d); q.push(d); } } return seen; };
const keptBy = new Map(); // motion3 module -> outside importers whose closure holds it
for (const [mod, list] of deps) {
	if (isM3(mod)) continue;
	if (!list.some(isM3)) continue;
	for (const m of closureFrom(mod)) { if (!keptBy.has(m)) keptBy.set(m, new Set()); keptBy.get(m).add(mod); }
}
const rows = [];
for (const mod of [...deps.keys()].filter(isM3).sort()) {
	if (reached.has(mod)) continue;
	const text = readFileSync(join(src, mod), "utf8");
	rows.push({ module: mod, lines: text.split("\n").length - (text.endsWith("\n") ? 1 : 0), status: statusOf.get(mod) ?? "not loaded", keptBy: [...(keptBy.get(mod) ?? [])].sort() });
}
const outside = new Map();
for (const r of rows) for (const k of r.keptBy) outside.set(k, (outside.get(k) ?? 0) + r.lines);
const summary = { notReached: rows.length, lines: rows.reduce((n, r) => n + r.lines, 0), deletableNow: rows.filter(r => !r.keptBy.length).length, deletableNowLines: rows.filter(r => !r.keptBy.length).reduce((n, r) => n + r.lines, 0),
	outsideImporters: [...outside].sort((a, b) => b[1] - a[1]).map(([module, lines]) => ({ module, keepsLines: lines })) };
// the group's own modules (the lanes' port list): who outside the group imports each, i.e. who must be ported or
// changed before pose-bind can delete it
const { LANES } = await import("./lanes.mjs");
const group = new Set(LANES.flatMap(l => l.modules));
const groupRows = [...group].sort().map(mod => ({ module: mod, importedBy: [...deps].filter(([m, list]) => !group.has(m) && list.includes(mod)).map(([m]) => m).sort() }));
writeFileSync(outFile, JSON.stringify({ summary, rows, group: groupRows }, null, 1));
if (textOut) writeFileSync(textOut, rows.map(r => `${r.module} (${r.lines}) ${r.status}; kept by: ${r.keptBy.join(" ") || "nothing"}`).join("\n") + "\n# the group's modules and who else imports them\n" + groupRows.map(r => `${r.module}: ${r.importedBy.join(" ") || "nothing outside the group"}`).join("\n") + "\n");
console.log(JSON.stringify({ ...summary, outsideImporters: summary.outsideImporters.length }));
