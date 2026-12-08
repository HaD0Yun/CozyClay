#!/usr/bin/env node
// Compares two shape oracle outputs (oracle.mjs, or the Rust runner writing the same files) case by case.
//   node compare.mjs <out a> <out b> [--tol 1e-5] [--surface 1e-4] [--report <file.json>] [--show N] [--only id,id]
// <out> is one set's folder (index-*.json and cases/). "The same" (PORT-shapes.md, pass line):
//   - every case of a is in b and no other; the same keys (order not compared), arrays the same length;
//   - strings (report lines, refusals, warnings, ids), booleans and null exactly;
//   - numbers |a - b| <= tol * max(1, |a|, |b|), NaN only with NaN; typed arrays item by item the same way;
//   - a geometry no solid step acted on: the same attributes, item sizes, counts and index, every value as above;
//     against a digest (an untraced JS case) the digest of the other side's arrays (mesh.mjs): counts exactly,
//     min and max as numbers, sum and sum of squares within tol * max(1, |a|, |b|, count * largest |value|);
//   - a geometry solid steps acted on (a group mesh with solidSteps, a trace's solid.output), where the triangles are
//     free: the same attribute names and item sizes, the same closed state and piece count, volume and area within
//     tol relative, bounds within tol of the bounding diagonal, and (both sides full) every vertex of each within
//     --surface (1e-4) of the diagonal from the other's surface.
// Exits 1 when any case differs or is missing.
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { arrayDigest, digestGeometry, farthestVertex, triangles } from "./mesh.mjs";

const argv = process.argv.slice(2), opt = (n) => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const tol = Number(opt("--tol") ?? 1e-5), surfaceTol = Number(opt("--surface") ?? 1e-4), reportFile = opt("--report"), show = Number(opt("--show") ?? 20);
const onlyArg = opt("--only"), only = onlyArg ? new Set(onlyArg.split(",")) : null;
const [A, B] = argv;
if (!A || !B) { console.error("usage: node compare.mjs <out a> <out b> [--tol 1e-5] [--surface 1e-4] [--report file] [--show N] [--only ids]"); process.exit(2); }

const SPECIAL = { inf: Infinity, "-inf": -Infinity, nan: NaN, "-0": -0 };
const READ = { f32: [4, "readFloatLE", Float32Array], f64: [8, "readDoubleLE", Float64Array], u32: [4, "readUInt32LE", Uint32Array], i32: [4, "readInt32LE", Int32Array], u16: [2, "readUInt16LE", Uint16Array], u8: [1, "readUInt8", Uint8Array], u8c: [1, "readUInt8", Uint8Array] };
/** The case's json with every typed array read back as a typed array (from the bin or inline). */
function load(dir, id) {
	const json = JSON.parse(readFileSync(join(dir, "cases", `${id}.json`), "utf8")), binFile = join(dir, "cases", `${id}.bin`);
	const bin = existsSync(binFile) ? readFileSync(binFile) : Buffer.alloc(0);
	const go = (v) => {
		if (Array.isArray(v)) return v.map(go);
		if (!v || typeof v !== "object") return v;
		const keys = Object.keys(v);
		if (keys.length === 1 && v.$ in SPECIAL) return SPECIAL[v.$];
		if (v.$ in READ && (v.bin || Array.isArray(v.v))) {
			const [size, read, Ctor] = READ[v.$];
			if (v.bin) { const [at, n] = v.bin, out = new Ctor(n); for (let i = 0; i < n; i += 1) out[i] = bin[read](at + i * size); return out; }
			return Ctor.from(v.v.map((x) => (typeof x === "object" && x ? SPECIAL[x.$] : x)));
		}
		return Object.fromEntries(keys.map((k) => [k, go(v[k])]));
	};
	return go(json);
}
const ids = (dir) => readdirSync(dir).filter((f) => /^index-\d+\.json$/.test(f)).flatMap((f) => JSON.parse(readFileSync(join(dir, f), "utf8")).map((r) => r.id));

const near = (x, y, scale = 1) => (Number.isNaN(x) || Number.isNaN(y) ? Number.isNaN(x) && Number.isNaN(y) : x === y || Math.abs(x - y) <= tol * Math.max(scale, Math.abs(x), Math.abs(y)));
const typed = (v) => ArrayBuffer.isView(v);
const isGeometry = (v) => v && typeof v === "object" && !Array.isArray(v) && (("attributes" in v && "index" in v) || ("digest" in v && v.digest && "attributes" in v.digest));
const digestOf = (g) => (g.digest ? g.digest : digestGeometry({ attributes: Object.fromEntries(Object.entries(g.attributes).map(([k, a]) => [k, { size: a.size, normalized: a.normalized, array: a.array }])), index: g.index, groups: g.groups, drawRange: g.drawRange }));

function diffDigest(a, b, path, out) {
	if (a.count !== b.count) { out.push({ path: `${path}/count`, a: a.count, b: b.count }); return; }
	const largest = Math.max(...a.min.map(Math.abs), ...a.max.map(Math.abs), 0);
	for (const k of ["min", "max"]) a[k].forEach((x, i) => { if (!near(x, b[k][i])) out.push({ path: `${path}/${k}/${i}`, a: x, b: b[k][i] }); });
	for (const k of ["sum", "sumsq"]) a[k].forEach((x, i) => { if (!near(x, b[k][i], a.count * (k === "sum" ? largest : largest * largest))) out.push({ path: `${path}/${k}/${i}`, a: x, b: b[k][i] }); });
}

function diffGeometry(a, b, path, out, solid) {
	const da = digestOf(a), db = digestOf(b);
	const na = Object.keys(da.attributes).sort().map((k) => `${k}:${da.attributes[k].size}`).join(","), nb = Object.keys(db.attributes).sort().map((k) => `${k}:${db.attributes[k].size}`).join(",");
	if (na !== nb) { out.push({ path: `${path}/attributes`, a: na, b: nb }); return; }
	if (solid) {
		if (da.closed !== db.closed) out.push({ path: `${path}/closed`, a: da.closed, b: db.closed });
		if (da.parts !== db.parts) out.push({ path: `${path}/parts`, a: da.parts, b: db.parts });
		const [ma, mb] = [da.measure, db.measure];
		if (!ma || !mb) { if (ma !== mb) out.push({ path: `${path}/measure`, a: !!ma, b: !!mb }); return; }
		for (const k of ["volume", "area"]) if (!(Math.abs(ma[k] - mb[k]) <= tol * Math.max(Math.abs(ma[k]), Math.abs(mb[k]), 1e-12))) out.push({ path: `${path}/${k}`, a: ma[k], b: mb[k] });
		const diagonal = Math.hypot(...[0, 1, 2].map((k) => ma.bounds.max[k] - ma.bounds.min[k]));
		for (const side of ["min", "max"]) for (let k = 0; k < 3; k += 1) if (!(Math.abs(ma.bounds[side][k] - mb.bounds[side][k]) <= tol * diagonal)) out.push({ path: `${path}/bounds/${side}/${k}`, a: ma.bounds[side][k], b: mb.bounds[side][k] });
		if (!a.digest && !b.digest && a.attributes.position && b.attributes.position) {
			const pa = a.attributes.position.array, pb = b.attributes.position.array;
			const ta = triangles(a.index, pa.length / 3, a.drawRange), tb = triangles(b.index, pb.length / 3, b.drawRange);
			const far = Math.max(farthestVertex(pa, ta, pb, tb), farthestVertex(pb, tb, pa, ta));
			if (!(far <= surfaceTol * diagonal)) out.push({ path: `${path}/surface`, a: 0, b: far / diagonal });
		}
		return;
	}
	if (!a.digest && !b.digest) {
		for (const k of Object.keys(a.attributes)) diff(a.attributes[k], b.attributes[k], `${path}/attributes/${k}`, out);
		diff(a.index, b.index, `${path}/index`, out);
		diff(a.groups, b.groups, `${path}/groups`, out);
		diff(a.drawRange, b.drawRange, `${path}/drawRange`, out);
		return;
	}
	for (const k of Object.keys(da.attributes)) diffDigest(da.attributes[k].digest, db.attributes[k].digest, `${path}/attributes/${k}`, out);
	if (!!da.index !== !!db.index) out.push({ path: `${path}/index`, a: !!da.index, b: !!db.index });
	else if (da.index) diffDigest(da.index, db.index, `${path}/index`, out);
	if (da.triangles !== db.triangles) out.push({ path: `${path}/triangles`, a: da.triangles, b: db.triangles });
	diff(da.groups, db.groups, `${path}/groups`, out);
}

function diff(a, b, path, out, context = {}) {
	if (out.length >= 8) return;
	if (typeof a === "number" || typeof b === "number") { if (typeof a !== "number" || typeof b !== "number" || !near(a, b)) out.push({ path, a, b }); return; }
	if (typed(a) || typed(b)) {
		if (typed(a) && typed(b)) {
			if (a.length !== b.length) { out.push({ path, a: `length ${a.length}`, b: `length ${b.length}` }); return; }
			for (let i = 0; i < a.length && out.length < 8; i += 1) if (!near(a[i], b[i])) out.push({ path: `${path}/${i}`, a: a[i], b: b[i] });
			return;
		}
		const [x, y] = [a, b].map((v) => (typed(v) ? arrayDigest(v, context.size ?? 0) : v?.digest));
		if (!x || !y) { out.push({ path, a: typeof a, b: typeof b }); return; }
		diffDigest(x, y, path, out);
		return;
	}
	if (a === null || b === null || typeof a !== "object" || typeof b !== "object") { if (a !== b) out.push({ path, a, b }); return; }
	if (isGeometry(a) || isGeometry(b)) {
		if (!isGeometry(a) || !isGeometry(b)) { out.push({ path, a: isGeometry(a) ? "geometry" : typeof a, b: isGeometry(b) ? "geometry" : typeof b }); return; }
		diffGeometry(a, b, path, out, context.solid === true);
		return;
	}
	if (Array.isArray(a) !== Array.isArray(b)) { out.push({ path, a: Array.isArray(a) ? "array" : "object", b: Array.isArray(b) ? "array" : "object" }); return; }
	if (Array.isArray(a)) {
		if (a.length !== b.length) out.push({ path, a: `length ${a.length}`, b: `length ${b.length}` });
		for (let i = 0; i < Math.min(a.length, b.length); i += 1) diff(a[i], b[i], `${path}/${i}`, out);
		return;
	}
	const ka = Object.keys(a), kb = Object.keys(b), extraA = ka.filter((k) => !(k in b)), extraB = kb.filter((k) => !(k in a));
	if (extraA.length || extraB.length) out.push({ path, a: `keys only here: ${extraA.join(",")}`, b: `keys only here: ${extraB.join(",")}` });
	// A mesh that solid steps acted on, and a solid step's answer, are compared as solids; instance arrays by their width.
	const solidMesh = Array.isArray(a.solidSteps) && a.solidSteps.length > 0;
	for (const k of ka) if (k in b) diff(a[k], b[k], `${path}/${k}`, out, { solid: (k === "geometry" && solidMesh) || (k === "output" && path.endsWith("/solid")), size: k === "matrix" ? 16 : k === "color" ? 3 : undefined });
}

const listA = ids(A), setB = new Set(ids(B));
const report = { tol, surfaceTol, same: 0, differ: 0, missing: 0, extra: 0, cases: [] };
for (const id of listA) {
	if (only && !only.has(id)) continue;
	if (!setB.has(id)) { report.missing += 1; report.cases.push({ id, missing: true }); continue; }
	const out = [];
	diff(load(A, id), load(B, id), "", out);
	if (out.length) { report.differ += 1; report.cases.push({ id, diffs: out }); } else report.same += 1;
}
const setA = new Set(listA);
report.extra = [...setB].filter((id) => !setA.has(id) && (!only || only.has(id))).length;
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
console.log(`cases ${only ? only.size : listA.length}: same ${report.same}, different ${report.differ}, missing ${report.missing}, extra ${report.extra} (tol ${tol}, surface ${surfaceTol})`);
for (const c of report.cases.slice(0, show)) console.log(`${c.id}: ${c.missing ? "missing in b" : c.diffs.map((d) => `${d.path} a=${JSON.stringify(d.a)?.slice(0, 80)} b=${JSON.stringify(d.b)?.slice(0, 80)}`).join(" | ")}`);
process.exit(report.differ || report.missing || report.extra ? 1 : 0);
