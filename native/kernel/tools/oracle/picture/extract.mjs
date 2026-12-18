#!/usr/bin/env node
// The picture corpus: saved Studio project files, made safe to keep (every prose string masked, the agent's asks
// dropped), deduplicated, counted by what the picture draws, and a spread of them chosen so that every object kind,
// material, finish, light, sky, look and effect that occurs is in it.
//   node extract.mjs --from <dir> [--from <dir> ...] --out <dir> [--count 200] [--sheet 24]
// Reads every project.json under each --from (a file or folder whose path has "requests", "req-" or a rows folder
// in it is skipped unread). Writes <out>/docs/<id>.json (the masked project), <out>/census.json (feature counts over
// every document and over the chosen ones), <out>/plan.json (the chosen documents with the figure look of the launch,
// the finish look and the frames to draw) and prints the counts. Never prints a string value of a document.
//
// Masking: a string value under a key named name, label, prompt, note, words, report, writer, used, design, missing,
// source or value-of-a-text, or any string with white space longer than 12 characters, becomes "m" and the first
// characters of its SHA-1 (same length as the original, at least 1), so equal strings stay equal (a part named in
// two places is still the same part) and no prose survives. stage.kernel.asks, stage.environmentImage and every
// character's identityImage are dropped (null); workflow is emptied.
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const argv = process.argv.slice(2), from = [];
let out = null, COUNT = 200, SHEET = 24;
for (let i = 0; i < argv.length; i++) {
	if (argv[i] === "--from") from.push(resolve(argv[++i]));
	else if (argv[i] === "--out") out = resolve(argv[++i]);
	else if (argv[i] === "--count") COUNT = Number(argv[++i]);
	else if (argv[i] === "--sheet") SHEET = Number(argv[++i]);
}
if (!from.length || !out) { console.error("usage: node extract.mjs --from <dir> --out <dir> [--count 200] [--sheet 24]"); process.exit(2); }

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

const PROSE_KEYS = new Set(["name", "label", "prompt", "note", "notes", "words", "report", "writer", "used", "design", "missing", "source", "title", "caption", "description", "summary", "story", "message", "reason", "why", "environment", "style"]);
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
	for (const s of doc.scenes?.scenes ?? []) {
		const st = s.stage ?? {};
		if (st.kernel?.asks) st.kernel.asks = [];
		if ("environmentImage" in st) st.environmentImage = null;
		for (const c of st.characters ?? []) if ("identityImage" in c) c.identityImage = null;
	}
	delete doc.savedAt;
	return clean(doc, "", "");
}

const sceneOf = d => { const all = d?.scenes?.scenes ?? []; return all.find(s => s.id === d?.scenes?.activeSceneId) ?? all[0]; };
const bucket = (x, edges) => { if (!Number.isFinite(x)) return "none"; for (const e of edges) if (x <= e) return `<=${e}`; return `>${edges.at(-1)}`; };
// What a document asks the picture to draw, as feature names (the census and the spread are over these).
function features(d) {
	const f = new Set(), s = sceneOf(d); if (!s) return f;
	const st = s.stage ?? {}, L = st.lighting ?? {};
	f.add(`form:${d.form ?? "none"}`);
	f.add(`lighting:${L.preset ?? "none"}`);
	f.add(`fog:${bucket(L.fog, [0, 0.15, 0.4])}`);
	f.add(`shadowSoftness:${bucket(L.shadowSoftness, [0, 0.3, 0.6])}`);
	f.add(`envLight:${bucket(L.envLight, [0, 0.5, 1])}`);
	f.add(`exposure:${bucket(L.exposure, [0.9, 1, 1.3])}`);
	f.add(`ambient:${bucket(L.ambient, [0, 0.5, 1])}`);
	f.add(`sky:${typeof L.sky === "object" && L.sky ? "object" : L.sky ? "colour" : "none"}`);
	f.add(`skyTop:${typeof L.skyTop === "object" && L.skyTop ? "object" : L.skyTop ? "colour" : "none"}`);
	f.add(`hdr:${L.hdr && typeof L.hdr === "object" ? Object.keys(L.hdr).sort().join("+") || "empty" : String(L.hdr ?? "none")}`);
	f.add(`floor:${st.floor ?? "unset"}`);
	f.add(`aspect:${st.shotAspect ?? "none"}`);
	for (const o of s.objects ?? []) {
		f.add(`renderer:${o.renderer}`);
		if (o.material) f.add(`material:${o.material}`);
		if (o.finish) f.add(`finish:${o.finish}`);
		if (o.material && o.finish) f.add(`material+finish:${o.material}+${o.finish}`);
		if (o.light) { f.add(`light:${o.light.type}`); f.add(`light:${o.light.type}:shadow:${!!o.light.shadow}`); if (o.light.flicker) f.add(`light:flicker`); if (o.light.aim) f.add("light:aim"); }
		if (o.glow) f.add(`glow:halo:${!!o.glow.halo}`);
		if (o.effect) { f.add(`effect:${o.effect.preset ?? "none"}`); if (o.effect.additive) f.add("effect:additive"); }
		if (o.opacity !== undefined && o.opacity < 1) f.add("opacity<1");
		if (o.hidden) f.add("hidden");
		if (o.path) f.add("path");
		if (o.attach) f.add("attach");
		if (o.renderer === "sculpt" && o.recipe) f.add("sculpt:recipe");
	}
	for (const c of st.characters ?? []) {
		f.add(`model:${c.model}`); f.add(`posture:${c.posture ?? "none"}`);
		if (c.look) f.add(`charLook:${typeof c.look === "string" ? c.look : "object"}`);
		if (typeof c.tint === "string") f.add("tint:colour"); else if (c.tint) f.add("tint:object");
		if (c.motionTake) f.add("take");
		if (c.hidden) f.add("character:hidden");
	}
	if ((s.shotDocument?.shots ?? []).length) f.add("shots"); else f.add("shots:none");
	if ((s.shotDocument?.shots ?? []).some(x => (x.cameraKeys ?? x.camera?.keys ?? []).length > 1)) f.add("camera:moves");
	return f;
}

// ---- read, mask, deduplicate -------------------------------------------------------------------------------------
const docs = new Map(); let files = 0, unreadable = 0, noScene = 0;
for (const root of from) for (const file of projectFiles(root)) {
	files++;
	let d; try { d = JSON.parse(readFileSync(file, "utf8")); } catch { unreadable++; continue; }
	if (!sceneOf(d)) { noScene++; continue; }
	const safe = sanitize(d), text = stable(safe), id = createHash("sha256").update(text).digest("hex").slice(0, 16);
	if (!docs.has(id)) docs.set(id, { id, doc: safe, bytes: text.length, features: features(safe), copies: 0 });
	docs.get(id).copies++;
}

// ---- census ------------------------------------------------------------------------------------------------------
const census = all => { const c = {}; for (const e of all) for (const k of e.features) c[k] = (c[k] ?? 0) + 1; return Object.fromEntries(Object.entries(c).sort()); };
const every = [...docs.values()];
const total = census(every);

// ---- spread: greedy cover (each feature up to 3 documents, rarest first), then a seeded fill ----------------------
const rng = (() => { let s = 0x9e3779b9; return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 2 ** 32; }; })();
const chosen = new Map(), have = {};
const take = e => { chosen.set(e.id, e); for (const k of e.features) have[k] = (have[k] ?? 0) + 1; };
const candidates = every.filter(e => e.bytes < 6e6).sort((a, b) => a.id < b.id ? -1 : 1);
for (const want of [1, 2, 3]) {
	for (const k of Object.keys(total).sort((a, b) => total[a] - total[b])) {
		if ((have[k] ?? 0) >= want) continue;
		const pool = candidates.filter(e => !chosen.has(e.id) && e.features.has(k));
		if (!pool.length || chosen.size >= COUNT) continue;
		// the one that adds most features still under `want`
		pool.sort((a, b) => [...b.features].filter(x => (have[x] ?? 0) < want).length - [...a.features].filter(x => (have[x] ?? 0) < want).length || (a.id < b.id ? -1 : 1));
		take(pool[0]);
	}
}
const rest = candidates.filter(e => !chosen.has(e.id));
while (chosen.size < Math.min(COUNT, candidates.length) && rest.length) take(rest.splice(Math.floor(rng() * rest.length), 1)[0]);

// ---- the plan: figure look of the launch, finish look, frames -------------------------------------------------------
// Rig characters (x-bot-tpose) are drawn in the look the Studio is launched with (src/lowvis/studio/figure.js): every
// look is launched once; documents without rig characters and most others go to the default (cube); a few with rig
// characters go to each other look. The finish follows the document (a box project: plain; else toon); a share of
// the documents is drawn again with the finish off (the stock draw, with its contact shading). Frames: the first,
// the middle and the last of the timeline. trace: the per-pass read-backs (beauty before the finish, prepass,
// marks, environment map) are recorded for every fourth document; passes: the depth and normal passes, every fifth.
const LOOKS = ["block", "box", "capsule", "stick", "man", "woman", "slab", "slab-core"];
const plan = [];
const withRig = [...chosen.values()].filter(e => e.features.has("model:x-bot-tpose")).sort((a, b) => a.id < b.id ? -1 : 1);
const lookOf = new Map();
withRig.forEach((e, i) => { if (i < LOOKS.length * 3) lookOf.set(e.id, LOOKS[i % LOOKS.length]); });
mkdirSync(join(out, "docs"), { recursive: true });
[...chosen.values()].sort((a, b) => a.id < b.id ? -1 : 1).forEach((e, i) => {
	writeFileSync(join(out, "docs", `${e.id}.json`), JSON.stringify(e.doc));
	const s = sceneOf(e.doc), fc = Math.max(1, Math.round(s.shotDocument?.frameCount ?? 360));
	const frames = [...new Set([0, Math.floor((fc - 1) / 2), fc - 1])];
	plan.push({ id: e.id, look: lookOf.get(e.id) ?? "cube", finish: e.doc.form === "box" ? "plain" : "toon", off: i % 6 === 0, frames, frameCount: fc, trace: i % 4 === 0, passes: i % 5 === 0, features: [...e.features].sort() });
});
// the owner's sheet: 24 frames that between them show as many features as they can
const sheet = [], seen = new Set();
const byGain = () => plan.filter(p => !sheet.some(s => s.id === p.id)).map(p => [p, p.features.filter(f => !seen.has(f)).length]).sort((a, b) => b[1] - a[1] || (a[0].id < b[0].id ? -1 : 1));
while (sheet.length < SHEET && plan.length > sheet.length) { const [p] = byGain()[0]; sheet.push({ id: p.id, frame: p.frames[Math.min(1, p.frames.length - 1)], finish: p.finish, look: p.look }); p.features.forEach(f => seen.add(f)); }

writeFileSync(join(out, "census.json"), JSON.stringify({ files, unreadable, noScene, distinct: docs.size, chosen: chosen.size, all: total, chosenCounts: census([...chosen.values()]), missing: Object.keys(total).filter(k => !census([...chosen.values()])[k]) }, null, "\t"));
writeFileSync(join(out, "plan.json"), JSON.stringify({ docs: plan, sheet }, null, "\t"));
const frames = plan.reduce((n, p) => n + p.frames.length * (p.off ? 2 : 1), 0);
console.log(JSON.stringify({ files, unreadable, noScene, distinct: docs.size, chosen: chosen.size, frames, features: Object.keys(total).length, featuresChosen: Object.keys(census([...chosen.values()])).length, looks: Object.fromEntries([...new Set(plan.map(p => p.look))].map(l => [l, plan.filter(p => p.look === l).length])), sheet: sheet.length }));
