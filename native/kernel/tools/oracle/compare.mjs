#!/usr/bin/env node
// Compares two oracle outputs (oracle.mjs, or a port's runner writing the same files) pair by pair.
//   node compare.mjs <out a> <out b> [--tol 1e-5] [--report <file.json>] [--show N]
// The same: every pair in a is in b (and no other); numbers within tol (|a - b| <= tol * max(1, |a|, |b|); a float32 or
// float64 array from the .bin file is read as its numbers); strings, booleans, null and the special forms of js-value.mjs
// exactly; objects the same set of keys (their order is not compared), arrays the same length, item by item. A pair
// that threw in a must throw in b: with the same message when a's was an Error whose message starts "engine-simple:"
// (words the writer reads), any message otherwise. Prints the count of pairs the same and different and the first
// differences (path, a, b); exits 1 when any pair differs.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2), opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const tol = Number(opt("--tol") ?? 1e-5), reportFile = opt("--report"), show = Number(opt("--show") ?? 20);
const [A, B] = argv;
if (!A || !B) { console.error("usage: node compare.mjs <out a> <out b> [--tol 1e-5] [--report <file.json>] [--show N]"); process.exit(2); }

const TYPED = { f32: [4, "readFloatLE"], f64: [8, "readDoubleLE"] };
const SPECIAL = { inf: Infinity, "-inf": -Infinity, nan: NaN, "-0": -0 };
function load(dir, k) {
	const j = JSON.parse(readFileSync(join(dir, "pairs", `${k}.json`), "utf8")), binFile = join(dir, "pairs", `${k}.bin`);
	return { j, bin: existsSync(binFile) ? readFileSync(binFile) : Buffer.alloc(0) };
}
const values = (node, bin) => { // a typed array's numbers, from the json or the bin
	if (node.bin) { const [size, read] = TYPED[node.$], [at, n] = node.bin, out = new Array(n); for (let i = 0; i < n; i++) out[i] = bin[read](at + i * size); return out; }
	return node.v.map(x => (typeof x === "object" && x ? SPECIAL[x.$] : x));
};
const isTyped = v => v && typeof v === "object" && !Array.isArray(v) && (v.$ === "f32" || v.$ === "f64" || /^(u8|i8|u16|i16|u32|i32|u8c)$/.test(v.$ ?? "")) && (v.bin || Array.isArray(v.v));
const asNum = v => (typeof v === "number" ? v : v && typeof v === "object" && Object.keys(v).length === 1 && v.$ in SPECIAL ? SPECIAL[v.$] : undefined);
const near = (x, y) => (Number.isNaN(x) || Number.isNaN(y) ? Number.isNaN(x) && Number.isNaN(y) : x === y || Math.abs(x - y) <= tol * Math.max(1, Math.abs(x), Math.abs(y)));

function diff(a, b, ba, bb, path, out, max = 8) {
	if (out.length >= max) return;
	const na = asNum(a), nb = asNum(b);
	if (na !== undefined || nb !== undefined) { if (na === undefined || nb === undefined || !near(na, nb)) out.push({ path, a, b }); return; }
	if (isTyped(a) || isTyped(b)) {
		if (!isTyped(a) || !isTyped(b) || a.$ !== b.$) { out.push({ path, a: a?.$, b: b?.$ }); return; }
		const va = values(a, ba), vb = values(b, bb);
		if (va.length !== vb.length) { out.push({ path, a: `length ${va.length}`, b: `length ${vb.length}` }); return; }
		for (let i = 0; i < va.length && out.length < max; i++) if (!near(va[i], vb[i])) out.push({ path: `${path}/${i}`, a: va[i], b: vb[i] });
		return;
	}
	if (a === null || b === null || typeof a !== "object" || typeof b !== "object") { if (a !== b) out.push({ path, a, b }); return; }
	if (Array.isArray(a) !== Array.isArray(b)) { out.push({ path, a: Array.isArray(a) ? "array" : "object", b: Array.isArray(b) ? "array" : "object" }); return; }
	if (Array.isArray(a)) {
		if (a.length !== b.length) out.push({ path, a: `length ${a.length}`, b: `length ${b.length}` });
		for (let i = 0; i < Math.min(a.length, b.length); i++) diff(a[i], b[i], ba, bb, `${path}/${i}`, out, max);
		return;
	}
	const ka = Object.keys(a), kb = Object.keys(b), only = ka.filter(k => !(k in b)), extra = kb.filter(k => !(k in a));
	if (only.length || extra.length) out.push({ path, a: `keys only here: ${only.join(",")}`, b: `keys only here: ${extra.join(",")}` });
	for (const k of ka) if (k in b) diff(a[k], b[k], ba, bb, `${path}/${k}`, out, max);
}

const ia = JSON.parse(readFileSync(join(A, "index.json"), "utf8")), ib = new Map(JSON.parse(readFileSync(join(B, "index.json"), "utf8")).map(r => [r.k, r]));
const report = { tol, same: 0, differ: 0, missing: 0, pairs: [] };
for (const r of ia) {
	if (!ib.has(r.k)) { report.missing++; report.pairs.push({ k: r.k, id: r.id, missing: true }); continue; }
	const x = load(A, r.k), y = load(B, r.k), out = [];
	if (x.j.id !== y.j.id) out.push({ path: "/id", a: x.j.id, b: y.j.id });
	else if (x.j.error !== undefined || y.j.error !== undefined) {
		if (x.j.error === undefined || y.j.error === undefined) out.push({ path: "/error", a: x.j.error ?? null, b: y.j.error ?? null });
		else if (x.j.thrown === "Error" && x.j.error.startsWith("engine-simple:") && x.j.error !== y.j.error) out.push({ path: "/error", a: x.j.error, b: y.j.error });
	} else diff(x.j, y.j, x.bin, y.bin, "", out);
	if (out.length) { report.differ++; report.pairs.push({ k: r.k, id: r.id, diffs: out }); } else report.same++;
}
report.missing += [...ib.keys()].filter(k => !ia.some(r => r.k === k)).length;
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
console.log(`pairs ${ia.length}: same ${report.same}, different ${report.differ}, missing ${report.missing} (tol ${tol})`);
for (const p of report.pairs.slice(0, show)) console.log(`${p.k} ${p.id}: ${p.missing ? "missing in b" : p.diffs.map(d => `${d.path} a=${JSON.stringify(d.a)?.slice(0, 80)} b=${JSON.stringify(d.b)?.slice(0, 80)}`).join(" | ")}`);
process.exit(report.differ || report.missing ? 1 : 0);
