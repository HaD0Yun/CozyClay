// The screen group's JS call graph: from the viewport's entry modules, every src module they import (transitively),
// with its line count and the group that ports it (PORT-FULL.md). Stops at React panels and at other groups' files.
// Usage: node callgraph.mjs <repo root> [--json out.json]
import { readFileSync, existsSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const root = resolve(process.argv[2] ?? ".");
const src = join(root, "src");
export const ENTRIES = [
	"controls.jsx", "object-gizmo.jsx", "stage-editor-gizmos.jsx", "stage-canvas-rigs.jsx", "stage-characters.jsx",
	"props.jsx", "planview.jsx", "dualview.jsx", "room.jsx", "grid-floor.jsx", "view-ghosts.jsx", "pose-key-ghosts.jsx",
	"draft-ghost.jsx", "physics-overlay.jsx", "physics-overlay.js", "crane-turn-rings.jsx", "posestudio.jsx", "pose-overlays.jsx",
	"use-rail-recording.jsx", "viewport-measurement.jsx", "fix-original-ghost.jsx", "held-object-edit.jsx",
	"sculpt-part-gizmo.jsx", "sculpt-stage.jsx", "lowvis/studio/skin.jsx", "editor-view-frame.js", "ui-scrub.js",
	"kernel/scene-kernel.js", "kernel/page-adapter.js", "kernel/kernel-doc.js", "kernel/box-kernel.js", "kernel/kernel-link.js",
	"document-store.js", "document-mirrors.js",
];
// PORT-FULL.md's other groups and what is already in the kernel
export function owner(rel) {
	if (/^sculpt[-.]|^shared-sculpt|^solid-shape/.test(rel) && !/^sculpt-(pick|part-gizmo|part-outline|stage)/.test(rel)) return "shape";
	if (/^(material-|object-look|primitive-look|stage-lighting|soft-shadows|stage-shadow-fit|light-blockers|stage-finish|stage-occlusion|render-passes|offscreen-export|effects\/|stage-hdr|stage-sky|stage-environment)/.test(rel)) return "picture";
	if (/^lowvis\/(pi|studio)\//.test(rel) && rel !== "lowvis/studio/skin.jsx") return "told";
	if (/^lowvis\/engine-simple\//.test(rel)) return "kernel:cc-motion";
	if (/^(panels|shell)\//.test(rel)) return "panel";
	return "screen";
}
const resolveImport = (from, spec) => {
	if (!spec.startsWith(".")) return null;
	const base = resolve(dirname(from), spec);
	for (const cand of [base, `${base}.js`, `${base}.jsx`, `${base}.mjs`, join(base, "index.js")]) if (existsSync(cand) && !cand.endsWith("/")) { try { readFileSync(cand); return cand; } catch { /* dir */ } }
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
	for (const m of text.matchAll(/(?:import|export)\s[^"'`;]*?from\s*["']([^"']+)["']|import\(\s*["']([^"']+)["']\s*\)/g)) {
		const target = resolveImport(file, m[1] ?? m[2]);
		if (!target || !target.startsWith(src)) continue;
		const r = relative(src, target);
		if (!deps.includes(r)) deps.push(r);
	}
	const who = owner(rel);
	graph.set(rel, { lines: text.split("\n").length - (text.endsWith("\n") ? 1 : 0), owner: who, deps });
	if (who === "screen") for (const d of deps) queue.push(join(src, d));
}
const rows = [...graph].sort(([a], [b]) => a.localeCompare(b));
if (process.argv.includes("--json")) writeFileSync(process.argv[process.argv.indexOf("--json") + 1], JSON.stringify(Object.fromEntries(rows), null, 1));
const total = {};
for (const [rel, row] of rows) { total[row.owner] = (total[row.owner] ?? 0) + row.lines; console.log(`${rel} (${row.lines}, ${row.owner}) -> ${row.deps.join(" ")}`); }
console.log("# lines by owner", JSON.stringify(total));
