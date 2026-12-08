#!/usr/bin/env node
// Calls across the pose lanes: for each lane, the names it imports from modules of another lane (from the import
// lines of the JS), so PORT-pose.md can list the signatures a lane must keep.
// Usage: node cross.mjs <repo root>
import { readFileSync, existsSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { LANES } from "./lanes.mjs";

const src = join(resolve(process.argv[2] ?? "."), "src");
const laneOf = new Map(LANES.flatMap(l => l.modules.map(m => [m, l.node])));
const resolveImport = (from, spec) => {
	if (!spec.startsWith(".")) return null;
	const base = resolve(dirname(from), spec);
	for (const c of [base, `${base}.js`, `${base}.jsx`, `${base}.mjs`, join(base, "index.js")]) if (existsSync(c) && statSync(c).isFile()) return c;
	return null;
};
const gives = new Map(); // lane -> Map(module -> Set(names)) used by other lanes
for (const [mod, lane] of laneOf) {
	const file = join(src, mod), text = readFileSync(file, "utf8");
	for (const m of text.matchAll(/import\s*\{([^}]*)\}\s*from\s*["']([^"']+)["']/g)) {
		const t = resolveImport(file, m[2]); if (!t) continue;
		const rel = relative(src, t), other = laneOf.get(rel);
		if (!other || other === lane) continue;
		const names = m[1].split(",").map(x => x.trim().split(/\s+as\s+/)[0]).filter(Boolean);
		if (!gives.has(other)) gives.set(other, new Map());
		const g = gives.get(other); if (!g.has(rel)) g.set(rel, new Set());
		for (const n of names) g.get(rel).add(n);
	}
}
for (const l of LANES) {
	const g = gives.get(l.node); if (!g) continue;
	console.log(`- ${l.node} gives: ${[...g].map(([m, n]) => `${m} ${[...n].sort().join(" ")}`).join("; ")}.`);
}
