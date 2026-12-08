#!/usr/bin/env node
// "The same" for pictures (PORT-FULL.md, pass line 4), for two folders of frames laid out as run-js.mjs writes them
// (<doc>/<name>.png): the JS original against itself (two runs, two machines) or a port's frames against the JS ones.
//   node compare.mjs <a dir> <b dir> [--out result.json] [--scenes] [--only <name regex>]
// Per frame present in both (same relative path):
//   size       both the same width and height, else the frame differs
//   d          per pixel the largest of the four channel differences, 0..255
//   le8        share of pixels with d <= 8;  mean: mean of d;  max: largest d
//   pass       le8 >= 0.99 and mean <= 2 (the pass line)
//   small      at a fixed size (480 wide, the frame's own aspect, box filtered): mean of d, and edge agreement: the
//              F1 of the two edge maps (Sobel of luma, edge where the magnitude > 64 of 255), an edge pixel counting
//              as met when the other map has an edge within one pixel
// --scenes also compares the <doc>/<name>.scene.json pairs (the JS draws): equal after uuids are renamed in order
// of first appearance; numbers by |a - b| <= 1e-5 * max(1, |a|, |b|), blob hashes exactly; prints the first path
// that differs. Prints a summary line and writes every case to --out.
import { readdirSync, readFileSync, statSync, writeFileSync, existsSync } from "node:fs";
import { join, relative } from "node:path";
import { readPng, shrink } from "./png.mjs";

const argv = process.argv.slice(2), dirs = [], opt = {};
for (let i = 0; i < argv.length; i++) { if (argv[i].startsWith("--")) { const k = argv[i].slice(2); opt[k] = k === "scenes" ? true : argv[++i]; } else dirs.push(argv[i]); }
if (dirs.length !== 2) { console.error("usage: node compare.mjs <a dir> <b dir> [--out result.json] [--scenes] [--only <regex>]"); process.exit(2); }
const [A, B] = dirs, only = opt.only ? new RegExp(opt.only) : null;
const walk = (d, ext, acc = []) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) { if (e.name !== "blobs") walk(p, ext, acc); } else if (p.endsWith(ext)) acc.push(relative(A, p)); } return acc; };

export function pictureMeasure(a, b) {
	if (a.width !== b.width || a.height !== b.height) return { size: false, pass: false, why: `${a.width}x${a.height} against ${b.width}x${b.height}` };
	const n = a.width * a.height; let le8 = 0, sum = 0, max = 0;
	for (let i = 0; i < n; i++) {
		const s = i * 4; const d = Math.max(Math.abs(a.rgba[s] - b.rgba[s]), Math.abs(a.rgba[s + 1] - b.rgba[s + 1]), Math.abs(a.rgba[s + 2] - b.rgba[s + 2]), Math.abs(a.rgba[s + 3] - b.rgba[s + 3]));
		if (d <= 8) le8++; sum += d; if (d > max) max = d;
	}
	const W = 480, H = Math.max(1, Math.round((480 * a.height) / a.width)), sa = shrink(a, W, H), sb = shrink(b, W, H);
	let smallSum = 0; for (let i = 0; i < W * H; i++) { const s = i * 4; smallSum += Math.max(Math.abs(sa.rgba[s] - sb.rgba[s]), Math.abs(sa.rgba[s + 1] - sb.rgba[s + 1]), Math.abs(sa.rgba[s + 2] - sb.rgba[s + 2]), Math.abs(sa.rgba[s + 3] - sb.rgba[s + 3])); }
	const ea = edges(sa), eb = edges(sb), near = (e, x, y) => { for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) { const X = x + dx, Y = y + dy; if (X >= 0 && Y >= 0 && X < W && Y < H && e[Y * W + X]) return true; } return false; };
	let na = 0, nb = 0, ma = 0, mb = 0;
	for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const i = y * W + x; if (ea[i]) { na++; if (near(eb, x, y)) ma++; } if (eb[i]) { nb++; if (near(ea, x, y)) mb++; } }
	const precision = na ? ma / na : 1, recall = nb ? mb / nb : 1, f1 = precision + recall ? (2 * precision * recall) / (precision + recall) : 0;
	const r = { size: true, le8: le8 / n, mean: sum / n, max, small: { width: W, height: H, mean: smallSum / (W * H), edgeF1: na + nb ? f1 : 1, edges: [na, nb] } };
	r.pass = r.le8 >= 0.99 && r.mean <= 2;
	return r;
}
function edges({ width: W, height: H, rgba }) {
	const L = new Float64Array(W * H), e = new Uint8Array(W * H);
	for (let i = 0; i < W * H; i++) L[i] = 0.2126 * rgba[i * 4] + 0.7152 * rgba[i * 4 + 1] + 0.0722 * rgba[i * 4 + 2];
	for (let y = 1; y < H - 1; y++) for (let x = 1; x < W - 1; x++) {
		const p = (dx, dy) => L[(y + dy) * W + x + dx];
		const gx = p(1, -1) + 2 * p(1, 0) + p(1, 1) - p(-1, -1) - 2 * p(-1, 0) - p(-1, 1), gy = p(-1, 1) + 2 * p(0, 1) + p(1, 1) - p(-1, -1) - 2 * p(0, -1) - p(1, -1);
		if (Math.hypot(gx, gy) > 64) e[y * W + x] = 1;
	}
	return e;
}

// ---- scene dumps ---------------------------------------------------------------------------------------------
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
function renameUuids(v) {
	const names = new Map(), name = (u) => { if (!names.has(u)) names.set(u, `u${names.size}`); return names.get(u); };
	const go = (x) => { if (typeof x === "string") return UUID.test(x) ? name(x) : x; if (Array.isArray(x)) return x.map(go); if (x && typeof x === "object") { const o = {}; for (const k of Object.keys(x)) o[UUID.test(k) ? name(k) : k] = go(x[k]); return o; } return x; };
	// nodes first, so the names follow the draw order and not the order of the maps
	return go(v);
}
function firstDiff(a, b, path = "") {
	if (typeof a === "number" && typeof b === "number") return (Number.isNaN(a) && Number.isNaN(b)) || a === b || Math.abs(a - b) <= 1e-5 * Math.max(1, Math.abs(a), Math.abs(b)) ? null : `${path}: ${a} vs ${b}`;
	if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a === b ? null : `${path}: ${JSON.stringify(a)?.slice(0, 60)} vs ${JSON.stringify(b)?.slice(0, 60)}`;
	if (Array.isArray(a) !== Array.isArray(b)) return `${path}: array against object`;
	if (Array.isArray(a)) { if (a.length !== b.length) return `${path}: length ${a.length} vs ${b.length}`; for (let i = 0; i < a.length; i++) { const d = firstDiff(a[i], b[i], `${path}[${i}]`); if (d) return d; } return null; }
	const ka = Object.keys(a).sort(), kb = Object.keys(b).sort();
	if (ka.join() !== kb.join()) return `${path}: keys ${ka.filter((k) => !kb.includes(k)).slice(0, 4)} | ${kb.filter((k) => !ka.includes(k)).slice(0, 4)}`;
	for (const k of ka) { const d = firstDiff(a[k], b[k], `${path}.${k}`); if (d) return d; }
	return null;
}
// three's object, material and texture ids (and the version counters of materials and textures) count up through the page's life: a run that opened another document
// first numbers the same scene differently. They are compared as the order they give, not as numbers.
function relabelIds(s) {
	// also the ids that lead a later pass's node rows ([id, shown, layers]) and key the shadow matrices (in draw order)
	const go = (x, key) => {
		if (Array.isArray(x)) return key === "nodes" ? x.map((y) => (Array.isArray(y) ? ["#", ...y.slice(1)] : go(y, key))) : x.map((y) => go(y, key));
		if (x && typeof x === "object") { if (key === "shadows") return Object.values(x).map((y) => go(y)); const o = {}; for (const k of Object.keys(x)) o[k] = ["id", "parent", "targetId", "bones", "version"].includes(k) ? "#" : go(x[k], k); return o; }
		return x;
	};
	return go(s);
}

const cases = []; let pass = 0, sizeDiff = 0, missing = 0;
for (const rel of walk(A, ".png").sort()) {
	if (only && !only.test(rel)) continue;
	const pb = join(B, rel);
	if (!existsSync(pb)) { missing++; cases.push({ frame: rel, missing: true }); continue; }
	const ra = readFileSync(join(A, rel)), rb = readFileSync(pb);
	const r = ra.equals(rb) ? { size: true, bytes: true, le8: 1, mean: 0, max: 0, pass: true } : { bytes: false, ...pictureMeasure(readPng(ra), readPng(rb)) };
	if (opt.scenes) {
		const sa = join(A, rel.replace(/\.png$/, ".scene.json")), sb = join(B, rel.replace(/\.png$/, ".scene.json"));
		if (existsSync(sa) && existsSync(sb)) {
			const ja = relabelIds(renameUuids(JSON.parse(readFileSync(sa, "utf8")))), jb = relabelIds(renameUuids(JSON.parse(readFileSync(sb, "utf8"))));
			for (const j of [ja, jb]) {
				for (const c of j.calls ?? []) { delete c.read; delete c.readDepth; } // read-backs: raw pass pixels, not part of the draw
				// needsUpdate flags say whether three redraws a shadow map at this call, which follows what the page drew
				// before (the viewport between captures), not the frame
				for (const d of j.dumps ?? []) { if (d.renderer?.shadowMap) delete d.renderer.shadowMap.needsUpdate; for (const n of d.nodes ?? []) if (n.light?.shadow) delete n.light.shadow.needsUpdate; }
			}
			r.scene = firstDiff(ja, jb) ?? "same";
		}
	}
	if (r.pass) pass++; if (r.size === false) sizeDiff++;
	cases.push({ frame: rel, ...r });
}
const worst = cases.filter((c) => !c.missing).sort((a, b) => (b.mean ?? 99) - (a.mean ?? 99)).slice(0, 5).map((c) => `${c.frame} mean ${c.mean?.toFixed(3)} le8 ${c.le8?.toFixed(4)}`);
const summary = { a: A, b: B, frames: cases.length, missing, pass, differ: cases.length - missing - pass, sizeDiff, bytesEqual: cases.filter((c) => c.bytes).length,
	meanOfMeans: cases.filter((c) => c.mean !== undefined).reduce((s, c) => s + c.mean, 0) / Math.max(1, cases.filter((c) => c.mean !== undefined).length),
	minLe8: Math.min(...cases.filter((c) => c.le8 !== undefined).map((c) => c.le8)), minEdgeF1: Math.min(...cases.filter((c) => c.small).map((c) => c.small.edgeF1)),
	scenesSame: opt.scenes ? cases.filter((c) => c.scene === "same").length : undefined, scenesDiffer: opt.scenes ? cases.filter((c) => c.scene && c.scene !== "same").map((c) => `${c.frame}: ${c.scene}`).slice(0, 10) : undefined, worst };
if (opt.out) writeFileSync(opt.out, JSON.stringify({ summary, cases }, null, "\t"));
console.log(JSON.stringify(summary));
