#!/usr/bin/env node
// Lane bind-panels: a generated widening of the commit corpus (panels-record.mjs) for the document measure only.
// For view.commit the reference is the page's document itself (PORT-FULL.md line 6: the session's document after the
// commit equals the document the page's stores hold), so changes can be generated without a page. Each recorded
// project's start is kept; then the same structural changes for every project, chosen by position from a seeded
// generator, never by name:
//   graft-objects / graft-stage / graft-shots   the objects, stage or shot document of a host corpus scene (an agent's
//                                               whole build arriving as one settled edit)
//   num, str        a number or string leaf of the scene changed (any depth, arrays included; the scene id kept)
//   drop-key        a key of a nested record removed;     add-key   a key added to a nested record
//   drop-object     the last object removed
//   undo, redo      the previous / next document of this sequence (the page's history keys)
//   short           the timeline length set to 1 (shots and pins past it stay: the patch check may refuse)
//   no-shots        the shot document removed;  scene-field  a scene field the ops do not reach added
//   scene           another scene id (the page opened another scene)
// Written: <out>/<project>.json { id, start: { state }, steps: [{ change, state: { doc } }] } (states carry only the
// document: the test measures the document alone for these).
//
//   node panels-gen.mjs <recorded panels dir> <host corpus dir> <out dir> [--seed 1]
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const [recDir, hostDir, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const seedArg = (() => { const i = argv.indexOf("--seed"); return i >= 0 ? Number(argv[i + 1]) : 1; })();
if (!recDir || !hostDir || !outDir) { console.error("usage: node panels-gen.mjs <recorded dir> <host dir> <out dir> [--seed n]"); process.exit(2); }
mkdirSync(outDir, { recursive: true });

function rng(seed) { let a = seed >>> 0; return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
const clone = (v) => JSON.parse(JSON.stringify(v));

/** Leaves (or records) of `v` as paths, below the scene (the scene's own id left out). */
function walk(v, path, out) {
	if (Array.isArray(v)) { out.records.push(path); v.forEach((x, i) => walk(x, [...path, i], out)); return out; }
	if (v && typeof v === "object") { if (path.length) out.objects.push(path); for (const k of Object.keys(v)) { if (!path.length && k === "id") continue; walk(v[k], [...path, k], out); } return out; }
	if (typeof v === "number") out.numbers.push(path);
	else if (typeof v === "string") out.strings.push(path);
	return out;
}
const at = (root, path) => path.reduce((x, k) => x?.[k], root);
const parentOf = (root, path) => at(root, path.slice(0, -1));

const hostScenes = readdirSync(hostDir).filter((n) => n.endsWith(".json") && !/requests|req-/.test(n)).sort().map((n) => {
	const d = JSON.parse(readFileSync(join(hostDir, n), "utf8")).document;
	const s = d?.scenes?.scenes?.find((x) => x.id === d.scenes.activeSceneId) ?? d?.scenes?.scenes?.[0];
	return s ?? null;
}).filter(Boolean);

const files = readdirSync(recDir).filter((n) => n.endsWith(".json") && !n.startsWith("log-")).sort();
let steps = 0;
files.forEach((n, index) => {
	const rec = JSON.parse(readFileSync(join(recDir, n), "utf8"));
	const r = rng(seedArg * 100003 + index);
	const pick = (list) => list.length ? list[Math.floor(r() * list.length)] : null;
	const host = hostScenes[index % hostScenes.length];
	const history = [clone(rec.start.state.doc)];
	let cursor = 0;
	const out = [];
	const push = (change, doc) => { history.splice(cursor + 1); history.push(doc); cursor = history.length - 1; out.push({ change, state: { doc } }); };
	const edit = (change, fn) => { const doc = clone(history[cursor]); fn(doc.scene); push(change, doc); };
	const leafs = (scene) => walk(scene, [], { numbers: [], strings: [], objects: [], records: [] });
	edit("graft-objects", (s) => { s.objects = clone(host.objects ?? []); });
	edit("graft-stage", (s) => { if (host.stage) s.stage = clone(host.stage); });
	edit("graft-shots", (s) => { if (host.shotDocument) s.shotDocument = clone(host.shotDocument); });
	for (let i = 0; i < 3; i++) edit("num", (s) => { const p = pick(leafs(s).numbers); if (p) parentOf(s, p)[p.at(-1)] += 0.37 + i; });
	edit("str", (s) => { const p = pick(leafs(s).strings); if (p) parentOf(s, p)[p.at(-1)] += "-g"; });
	edit("drop-key", (s) => { const p = pick(leafs(s).objects.filter((q) => q.length > 1)); if (p) { const o = at(s, p); const k = pick(Object.keys(o)); if (k !== null && !Array.isArray(o)) delete o[k]; } });
	edit("add-key", (s) => { const p = pick(leafs(s).objects.filter((q) => !Array.isArray(at(s, q)))); if (p) at(s, p).generated = r() < 0.5 ? 1.25 : "g"; });
	edit("drop-object", (s) => { if (Array.isArray(s.objects) && s.objects.length) s.objects.pop(); });
	const step = (change, to) => { cursor = to; out.push({ change, state: { doc: clone(history[cursor]) } }); };
	step("undo", cursor - 1);
	step("undo", cursor - 1);
	step("redo", cursor + 1);
	edit("num", (s) => { const p = pick(leafs(s).numbers); if (p) parentOf(s, p)[p.at(-1)] -= 1.5; });
	edit("short", (s) => { if (s.shotDocument && typeof s.shotDocument === "object") s.shotDocument.frameCount = 1; });
	step("undo", cursor - 1);
	edit("no-shots", (s) => { delete s.shotDocument; });
	edit("scene-field", (s) => { s.generatedField = { at: r() }; });
	step("undo", cursor - 1);
	step("redo", cursor + 1);
	edit("scene", (s) => { s.id = `${s.id}-other`; });
	edit("num", (s) => { const p = pick(leafs(s).numbers); if (p) parentOf(s, p)[p.at(-1)] *= 2; });
	// the scene switch changes the document's active scene id too
	for (const st of out) if (st.state.doc.scene?.id?.endsWith?.("-other")) st.state.doc.activeSceneId = st.state.doc.scene.id;
	steps += out.length;
	writeFileSync(join(outDir, n), JSON.stringify({ id: rec.id, start: { state: rec.start.state }, steps: out }));
});
console.log(`panels-gen: projects ${files.length}, steps ${steps}, host scenes ${hostScenes.length}, seed ${seedArg}`);
