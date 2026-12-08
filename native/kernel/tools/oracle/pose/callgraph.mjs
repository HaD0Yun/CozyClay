// The pose group's JS call graph: from the pose and IK editing entry modules (and the motion domain that loads a
// project's takes and edits), every src module they import, transitively, with its line count and its owner.
// Follows only modules the pose group owns (its own files and src/motion3/); edges into other groups are listed.
// Usage: node callgraph.mjs <repo root> [--json out.json]
import { readFileSync, existsSync, writeFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const root = resolve(process.argv[2] ?? ".");
const src = join(root, "src");
import { ENTRIES, owner } from "./callgraph-owner.mjs";
const resolveImport = (from, spec) => {
	if (!spec.startsWith(".")) return null;
	const base = resolve(dirname(from), spec);
	for (const cand of [base, `${base}.js`, `${base}.jsx`, `${base}.mjs`, join(base, "index.js")]) if (existsSync(cand) && statSync(cand).isFile()) return cand;
	return null;
};
const graph = new Map();
const queue = ENTRIES.map(e => join(src, e)).filter(existsSync);
while (queue.length) {
	const file = queue.shift();
	const rel = relative(src, file);
	if (graph.has(rel)) continue;
	const text = readFileSync(file, "utf8");
	const deps = [];
	for (const m of text.matchAll(/(?:import|export)\s[^"'`;]*?from\s*["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)|^import\s+["']([^"']+)["']/gm)) {
		const target = resolveImport(file, m[1] ?? m[2] ?? m[3]);
		if (!target || !target.startsWith(src)) continue;
		const r = relative(src, target);
		if (!deps.includes(r)) deps.push(r);
	}
	const who = owner(rel);
	graph.set(rel, { lines: text.split("\n").length - (text.endsWith("\n") ? 1 : 0), owner: who, deps });
	if (who === "pose" || who === "motion3") for (const d of deps) if (/\.(m?js|jsx)$/.test(d)) queue.push(join(src, d));
}
const rows = [...graph].sort(([a], [b]) => a.localeCompare(b));
if (process.argv.includes("--json")) writeFileSync(process.argv[process.argv.indexOf("--json") + 1], JSON.stringify(Object.fromEntries(rows), null, 1));
const total = {};
for (const [rel, row] of rows) { total[row.owner] = (total[row.owner] ?? 0) + row.lines; console.log(`${rel} (${row.lines}, ${row.owner}) -> ${row.deps.join(" ")}`); }
console.log("# lines by owner", JSON.stringify(total));
