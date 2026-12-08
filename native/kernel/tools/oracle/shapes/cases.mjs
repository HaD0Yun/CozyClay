#!/usr/bin/env node
// Builds the case lists the shape oracle runs, from corpora extracted earlier (no request text in any of them):
//   node cases.mjs --objects <records.jsonl> --csg <dir with *.json> --calls <calls.jsonl> --out <dir>
// Writes <out>/cases-objects.jsonl, cases-calls.jsonl, cases-csg.jsonl: one case per line,
//   { id, set, input: { recipe } | { recipe, edits }, stored?: { footprint, height }, trace?: true }.
// trace marks the cases the oracle writes in full with module traces: one in --every (64) by a hash of the id, and
// every case that brings a feature (shape kind, op, detail, gradient, repeat, mirror, smooth, facets, closed, holes,
// scatter item and spread, material) fewer than --cover (24) marked cases of its set had.
// objects: a stored sculpt record's recipe (and the box it was stored with); csg: a recipe whose parts carry ops;
// calls: a recipe or an edit list as the object tool received it (refusals included).
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2), opt = (n) => { const i = argv.indexOf(n); return i < 0 ? null : argv[i + 1]; };
const out = opt("--out");
if (!out) { console.error("usage: node cases.mjs --objects <records.jsonl> --csg <dir> --calls <calls.jsonl> --out <dir>"); process.exit(2); }
mkdirSync(out, { recursive: true });
const every = Number(opt("--every") ?? 64), cover = Number(opt("--cover") ?? 24);
const hash = (text) => { let h = 0x811c9dc5; for (let i = 0; i < text.length; i += 1) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193); return h >>> 0; };
function features(input) {
	const out = new Set(), parts = Array.isArray(input?.recipe?.parts) ? input.recipe.parts : [];
	for (const part of [...parts, ...(Array.isArray(input?.edits) ? input.edits.map((e) => e?.add ?? e).filter(Boolean) : [])]) {
		if (!part || typeof part !== "object") continue;
		out.add(`shape:${part.shape}`);
		if (part.op) out.add(`op:${part.op}:${part.shape}`);
		for (const key of ["detail", "gradient", "repeat", "mirror", "smooth", "facets", "closed", "holes", "taper", "roundness"]) if (part[key] !== undefined && part[key] !== false && part[key] !== 0) out.add(`${key}:${part.shape}`);
		if (part.shape === "scatter") out.add(`scatter:${part.item}:${part.spread}`);
		if (part.material) out.add(`material:${part.material}`);
	}
	if (input?.edits !== undefined) out.add("edits");
	return out;
}
function mark(rows) {
	const seen = new Map();
	for (const row of rows) {
		const f = [...features(row.input)];
		if (hash(row.id) % every === 0 || f.some((x) => (seen.get(x) ?? 0) < cover)) {
			row.trace = true;
			for (const x of f) seen.set(x, (seen.get(x) ?? 0) + 1);
		}
	}
	return rows;
}
const lines = (file) => readFileSync(file, "utf8").split("\n").filter(Boolean).map((line) => JSON.parse(line));
const write = (name, rows) => { mark(rows); writeFileSync(join(out, `cases-${name}.jsonl`), rows.map((row) => JSON.stringify(row)).join("\n") + "\n"); return { cases: rows.length, traced: rows.filter((row) => row.trace).length }; };
const counts = {};
if (opt("--objects")) {
	counts.objects = write("objects", lines(opt("--objects")).map((row, n) => ({
		id: `obj-${String(n).padStart(5, "0")}`, set: "objects", input: { recipe: row.record.recipe },
		stored: { footprint: row.record.footprint ?? null, height: row.record.height ?? null },
	})));
}
if (opt("--csg")) {
	const rows = [];
	for (const file of readdirSync(opt("--csg")).filter((f) => f.endsWith(".json")).sort()) {
		for (const row of JSON.parse(readFileSync(join(opt("--csg"), file), "utf8"))) rows.push({ id: `csg-${file.slice(0, -5)}-${row.id}`, set: "csg", input: { recipe: row.recipe } });
	}
	counts.csg = write("csg", rows);
}
if (opt("--calls")) {
	counts.calls = write("calls", lines(opt("--calls")).map((row) => ({ id: row.id, set: "calls", input: row.kind === "edits" ? { recipe: row.recipe, edits: row.edits } : { recipe: row.recipe } })));
}
console.log(JSON.stringify(counts));
