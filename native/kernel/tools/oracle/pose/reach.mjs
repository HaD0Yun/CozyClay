#!/usr/bin/env node
// What the pose oracle's runs reached: from the caller edges of the trace dumps (every exported src function counted
// by its traced caller) and the V8 coverage of each session, per module of the pose group's static graph
// (callgraph.mjs) and per module of src/motion3:
//   reached from pose: an exported function called by a pose group function, or by a src/motion3 function reached
//                      that way (the walk does not go on through other owners' functions)
//   reached otherwise: called during the runs only from outside the pose group (other Studio features)
//   loaded only:       the module ran (its top level) but none of its functions was called
//   not loaded:        the module never ran in the page
// Usage: node reach.mjs <repo root> <run dir> <out.json> [--text out.txt]
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { createGunzip } from "node:zlib";
import { createReadStream } from "node:fs";
import { join, resolve } from "node:path";
import { owner } from "./callgraph-owner.mjs";

const [rootArg, runDir, outFile] = process.argv.slice(2).filter(a => !a.startsWith("--"));
const textOut = process.argv.includes("--text") ? process.argv[process.argv.indexOf("--text") + 1] : null;
const root = resolve(rootArg), src = join(root, "src");
const edges = new Map(), counts = new Map(), phaseOf = new Map();
// the first line of each dump (raw/<id>.<phase>.jsonl, or heads/<id>.<phase>.json once the raw dumps are gone)
const headDir = existsSync(join(runDir, "raw")) ? "raw" : "heads";
for (const name of readdirSync(join(runDir, headDir)).filter(n => /\.(jsonl?|jsonl\.gz)$/.test(n)).sort()) {
	const phase = name.replace(/\.(jsonl?|jsonl\.gz)$/, "").split(".").at(-1);
	const stream = createReadStream(join(runDir, headDir, name));
	const lines = createInterface({ input: name.endsWith(".gz") ? stream.pipe(createGunzip()) : stream });
	for await (const line of lines) {
		const head = JSON.parse(line);
		for (const [k, v] of Object.entries(head.counts ?? {})) { counts.set(k, (counts.get(k) ?? 0) + v); if (!phaseOf.has(k)) phaseOf.set(k, new Set()); phaseOf.get(k).add(phase); }
		for (const [k, v] of Object.entries(head.edges ?? {})) edges.set(k, (edges.get(k) ?? 0) + v);
		break;
	}
}
const cov = {};
for (const name of readdirSync(join(runDir, "coverage"))) {
	const part = JSON.parse(readFileSync(join(runDir, "coverage", name), "utf8"));
	for (const [file, fns] of Object.entries(part)) { const have = cov[file] ??= {}; for (const [k, n] of Object.entries(fns)) have[k] = (have[k] ?? 0) + n; }
}
const modOf = key => key.slice(0, key.indexOf("#"));
const isPose = key => owner(modOf(key)) === "pose";
// reached from pose: closure over the caller edges from every pose group function
const out = new Map();
for (const [edge, n] of edges) { const [from, to] = edge.split(">"); if (!out.has(from)) out.set(from, []); out.get(from).push(to); }
const fromPose = new Set();
const queue = [...counts.keys()].filter(isPose);
for (const k of queue) fromPose.add(k);
// the walk goes on only through the group's own functions and src/motion3's: a generic dispatcher of another owner
// (the command bus's actingAs, a store's write) would otherwise hand pose editing every command it ever runs
const walkOn = key => { const o = owner(modOf(key)); return o === "pose" || o === "motion3"; };
while (queue.length) { const k = queue.shift(); if (!walkOn(k)) continue; for (const t of out.get(k) ?? []) if (!fromPose.has(t)) { fromPose.add(t); queue.push(t); } }
// the static graph's modules, and every motion3 module
const graph = JSON.parse(readFileSync(join(runDir, "..", "static-graph.json"), "utf8"));
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]);
const motion3 = walk(join(src, "motion3")).filter(f => /\.(m?js|jsx)$/.test(f)).map(f => f.slice(src.length + 1));
const modules = [...new Set([...Object.keys(graph), ...motion3])].sort();
const rows = [];
for (const rel of modules) {
	const text = existsSync(join(src, rel)) ? readFileSync(join(src, rel), "utf8") : "";
	const lines = text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
	const exported = [...text.matchAll(/^export (?:async )?function\*? ?([A-Za-z_$][\w$]*)|^export (?:const|let) ([A-Za-z_$][\w$]*) = (?:async\b|function\b|\(|[A-Za-z_$][\w$]* =>)/gm)].map(m => m[1] ?? m[2]);
	for (const m of text.matchAll(/^export \{([^}]*)\};?\s*$/gm)) for (const part of m[1].split(",")) {
		const local = part.trim().split(/\s+as\s+/)[0].trim();
		if (local && !exported.includes(local) && (new RegExp(`^(async )?function\\*? ?${local}\\s*\\(`, "m").test(text) || new RegExp(`^const ${local} = (async\\b|function\\b|\\(|[A-Za-z_$][\\w$]* =>)`, "m").test(text))) exported.push(local);
	}
	const keys = exported.map(n => `${rel}#${n}`);
	const called = keys.filter(k => counts.has(k));
	const viaPose = called.filter(k => fromPose.has(k));
	const fns = cov[rel] ? Object.entries(cov[rel]) : null;
	const internal = fns ? fns.filter(([k]) => !k.startsWith("@")).map(([k, n]) => [k.slice(0, k.lastIndexOf("@")), n]) : [];
	const status = viaPose.length ? "reached from pose" : called.length || internal.some(([, n]) => n > 0) ? (fns && internal.some(([, n]) => n > 0) || called.length ? "reached otherwise" : "loaded only") : fns ? "loaded only" : "not loaded";
	rows.push({ module: rel, owner: owner(rel), lines, status, exported: exported.length, called: called.length, viaPose: viaPose.map(k => k.split("#")[1]),
		otherwise: called.filter(k => !fromPose.has(k)).map(k => k.split("#")[1]),
		notCalled: keys.filter(k => !counts.has(k)).map(k => k.split("#")[1]),
		phases: Object.fromEntries(viaPose.map(k => [k.split("#")[1], [...(phaseOf.get(k) ?? [])].sort()])),
		functionsCovered: internal.filter(([, n]) => n > 0).length, functionsTotal: internal.length });
}
const sum = (f) => rows.filter(f).reduce((n, r) => n + r.lines, 0);
const summary = {
	modules: rows.length,
	motion3: { modules: rows.filter(r => r.owner === "motion3").length, lines: sum(r => r.owner === "motion3"),
		byStatus: Object.fromEntries(["reached from pose", "reached otherwise", "loaded only", "not loaded"].map(s => [s, { modules: rows.filter(r => r.owner === "motion3" && r.status === s).length, lines: sum(r => r.owner === "motion3" && r.status === s) }])) },
	pose: { modules: rows.filter(r => r.owner === "pose").length, lines: sum(r => r.owner === "pose"),
		byStatus: Object.fromEntries(["reached from pose", "reached otherwise", "loaded only", "not loaded"].map(s => [s, { modules: rows.filter(r => r.owner === "pose" && r.status === s).length, lines: sum(r => r.owner === "pose" && r.status === s) }])) },
};
writeFileSync(outFile, JSON.stringify({ summary, rows, edgesFromPose: [...edges].filter(([e]) => isPose(e.split(">")[0]) && !isPose(e.split(">")[1])).map(([e, n]) => [e, n]).sort() }, null, 1));
if (textOut) writeFileSync(textOut, rows.map(r => `${r.module} (${r.lines}, ${r.owner}) ${r.status}; from pose: ${r.viaPose.join(" ") || "-"}; otherwise: ${r.otherwise.join(" ") || "-"}; not called: ${r.notCalled.join(" ") || "-"}`).join("\n") + "\n");
console.log(JSON.stringify(summary));
