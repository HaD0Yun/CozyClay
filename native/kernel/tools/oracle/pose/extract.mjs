#!/usr/bin/env node
// The pose corpus: saved Studio project files whose cast the pose and IK editor can work on, made safe to keep (every
// prose string masked as the picture corpus masks it, the agent's asks dropped), deduplicated, and a spread of them
// chosen over what pose editing and loading read (rig model, take or none, saved pose, saved IK edits, pins, timing
// edits, baked fixes, cast size, take length).
//   node extract.mjs --from <dir> [--from <dir> ...] --out <dir> [--count 64]
// Reads every project.json under each --from (a path with "requests", "req-" or a rows folder in it is skipped
// unread). Writes <out>/projects/<id>.cclayproject (the masked project), <out>/projects.json (the chosen ones with
// their features) and <out>/census.json (feature counts over all and over the chosen). Prints counts only.
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const argv = process.argv.slice(2), from = [];
let out = null, COUNT = 64;
for (let i = 0; i < argv.length; i++) {
	if (argv[i] === "--from") from.push(resolve(argv[++i]));
	else if (argv[i] === "--out") out = resolve(argv[++i]);
	else if (argv[i] === "--count") COUNT = Number(argv[++i]);
}
if (!from.length || !out) { console.error("usage: node extract.mjs --from <dir> --out <dir> [--count 64]"); process.exit(2); }

const FORBIDDEN = p => /requests|req-/.test(p) || /(^|\/)rows[^/]*(\/|$)/.test(p);
function* projectFiles(dir) {
	if (FORBIDDEN(dir)) return;
	let st; try { st = statSync(dir); } catch { return; }
	if (st.isFile()) { if (dir.endsWith("project.json")) yield dir; return; }
	let names; try { names = readdirSync(dir, { withFileTypes: true }); } catch { return; }
	for (const e of names) {
		const p = join(dir, e.name);
		if (FORBIDDEN(p)) continue;
		if (e.isDirectory()) yield* projectFiles(p);
		else if (e.name === "project.json") yield p;
	}
}
// The picture corpus's masking (tools/oracle/picture/extract.mjs), plus the take's writer notes (spec.lowvis).
const PROSE_KEYS = new Set(["name", "label", "prompt", "note", "notes", "words", "report", "writer", "used", "design", "missing", "source", "title", "caption", "description", "summary", "story", "message", "reason", "why", "environment", "style", "subject"]);
const mask = s => { const h = createHash("sha1").update(s).digest("hex"); const n = Math.max(1, s.length); let m = "m"; while (m.length < n) m += h; return m.slice(0, n); };
function clean(v, key, parentKey) {
	if (typeof v === "string") {
		if (PROSE_KEYS.has(key) || (key === "value" && parentKey === "text") || (/\s/.test(v) && v.length > 12)) return mask(v);
		return v;
	}
	if (Array.isArray(v)) return v.map(x => clean(x, key, parentKey));
	if (v && typeof v === "object") { const o = {}; for (const k of Object.keys(v)) o[k] = clean(v[k], k, key); return o; }
	return v;
}
const stable = v => Array.isArray(v) ? `[${v.map(stable).join(",")}]` : v && typeof v === "object" ? `{${Object.keys(v).sort().map(k => `${JSON.stringify(k)}:${stable(v[k])}`).join(",")}}` : JSON.stringify(v);
function sanitize(d) {
	const doc = structuredClone(d);
	if (doc.workflow) doc.workflow = { version: doc.workflow.version ?? 1, nodes: [], edges: [] };
	delete doc.pending; delete doc.savedAt;
	if (doc.resources) doc.resources = { ...doc.resources, assets: [] };
	for (const s of doc.scenes?.scenes ?? []) {
		const st = s.stage ?? {};
		if (st.kernel?.asks) st.kernel.asks = [];
		if ("environmentImage" in st) st.environmentImage = null;
		for (const c of st.characters ?? []) {
			if ("identityImage" in c) c.identityImage = null;
			if (c.motionTake?.spec?.lowvis) delete c.motionTake.spec.lowvis;
		}
	}
	return clean(doc, "", "");
}
const sceneOf = d => { const all = d?.scenes?.scenes ?? []; return all.find(s => s.id === d?.scenes?.activeSceneId) ?? all[0]; };
const bucket = (x, edges) => { if (!Number.isFinite(x)) return "none"; for (const e of edges) if (x <= e) return `<=${e}`; return `>${edges.at(-1)}`; };
function features(d) {
	const f = new Set(), s = sceneOf(d); if (!s) return f;
	const cast = s.stage?.characters ?? [];
	f.add(`cast:${bucket(cast.length, [0, 1, 2, 4])}`);
	for (const c of cast) {
		f.add(`model:${c.model}`);
		f.add(c.motionTake ? (c.motionTake.spec?.raw ? "take:raw" : "take:spec") : "take:none");
		if (c.motionTake) f.add(`frames:${bucket(c.motionTake.spec?.frames, [48, 96, 144, 240])}`);
		if (c.motionTake?.edit) f.add("take:edit");
		if (c.motionTake?.baked) f.add("take:baked");
		if (c.pose) f.add("pose");
		if (c.ikEdits?.keys?.length) f.add("ikEdits:keys");
		if (c.ikEdits?.pins?.length) f.add("ikEdits:pins");
		if (c.parent) f.add("parent");
		if (c.hidden) f.add("hidden");
		if (c.look !== undefined) f.add(`look:${c.look === null ? "null" : typeof c.look === "string" ? c.look : "object"}`);
		if (c.scale !== undefined && c.scale !== 1) f.add("scaled");
	}
	if ((s.objects ?? []).some(o => o.attach)) f.add("attach");
	f.add(`form:${d.form ?? "none"}`);
	return f;
}
const docs = new Map(); let files = 0, unreadable = 0, noScene = 0, noCast = 0;
for (const root of from) for (const file of projectFiles(root)) {
	files++;
	let d; try { d = JSON.parse(readFileSync(file, "utf8")); } catch { unreadable++; continue; }
	const s = sceneOf(d);
	if (!s) { noScene++; continue; }
	if (!(s.stage?.characters ?? []).length) { noCast++; continue; }
	const safe = sanitize(d), id = createHash("sha256").update(stable(safe)).digest("hex").slice(0, 16);
	if (!docs.has(id)) docs.set(id, { id, doc: safe, features: features(safe) });
}
// a spread: repeatedly take the document that adds the most features not yet seen twice, ties by id
const all = [...docs.values()].sort((a, b) => a.id.localeCompare(b.id));
const seen = new Map(), chosen = [];
while (chosen.length < Math.min(COUNT, all.length)) {
	let best = null, bestScore = -1;
	for (const row of all) {
		if (chosen.includes(row)) continue;
		let score = 0;
		for (const k of row.features) score += Math.max(0, 3 - (seen.get(k) ?? 0));
		if (score > bestScore) { best = row; bestScore = score; }
	}
	chosen.push(best);
	for (const k of best.features) seen.set(k, (seen.get(k) ?? 0) + 1);
}
mkdirSync(join(out, "projects"), { recursive: true });
for (const row of chosen) writeFileSync(join(out, "projects", `${row.id}.cclayproject`), JSON.stringify(row.doc));
const census = (rows) => { const m = {}; for (const r of rows) for (const k of r.features) m[k] = (m[k] ?? 0) + 1; return Object.fromEntries(Object.entries(m).sort()); };
writeFileSync(join(out, "projects.json"), JSON.stringify(chosen.map(r => ({ id: r.id, features: [...r.features].sort() })), null, 1));
writeFileSync(join(out, "census.json"), JSON.stringify({ files, unreadable, noScene, noCast, distinct: all.length, chosen: chosen.length, all: census(all), chosenCensus: census(chosen) }, null, 1));
console.log(JSON.stringify({ files, unreadable, noScene, noCast, distinct: all.length, chosen: chosen.length }));
