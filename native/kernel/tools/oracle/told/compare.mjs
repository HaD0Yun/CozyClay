#!/usr/bin/env node
// Compares two told oracle outputs (oracle-compile.mjs or oracle-answer.mjs, or a port's runner writing the same
// files) record by record.
//   node compare.mjs <out a> <out b> [--tol 1e-5] [--report <file.json>] [--show N] [--subset]
// (--subset: a is a part of b's records, as a second run over a shard; b's other records are not counted missing)
// The same (PORT-told.md "The pass line"):
//   - text a model reads (every string: an answer's text, told lines, errors, refusals) the same characters; the one
//     wall time in a compile answer's first line ("build 12.3 ms") is masked first (both sides);
//   - numbers within tol (|a - b| <= tol * max(1, |a|, |b|)), NaN only with NaN, infinities exactly; booleans, null and
//     the forms of ../js-value.mjs exactly; objects the same set of keys (order not compared), arrays the same length;
//   - a call that threw in a throws in b with the same message;
//   - images: the same count, width and height; pixels the same (sha256 of the decoded RGBA), or, when both PNG files
//     are kept (out/img), by the picture measure of PORT-FULL.md 4: at least 99 % of pixels within 8 of 255 on their
//     largest channel difference and a mean of at most 2 of 255 (counted apart as "image near");
//   - the clip file the call left: the same sha256 (its wall time written as 0).
// Exits 1 when any record differs or is missing.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { decodePng } from "./png.mjs";

const argv = process.argv.slice(2), opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const subset = argv.includes("--subset"); if (subset) argv.splice(argv.indexOf("--subset"), 1);
const tol = Number(opt("--tol") ?? 1e-5), reportFile = opt("--report"), show = Number(opt("--show") ?? 20);
const [A, B] = argv;
if (!A || !B) { console.error("usage: node compare.mjs <out a> <out b> [--tol 1e-5] [--report <file.json>] [--show N]"); process.exit(2); }

const SPECIAL = { inf: Infinity, "-inf": -Infinity, nan: NaN, "-0": -0 };
const asNum = v => (typeof v === "number" ? v : v && typeof v === "object" && Object.keys(v).length === 1 && v.$ in SPECIAL ? SPECIAL[v.$] : undefined);
const near = (x, y) => (Number.isNaN(x) || Number.isNaN(y) ? Number.isNaN(x) && Number.isNaN(y) : x === y || Math.abs(x - y) <= tol * Math.max(1, Math.abs(x), Math.abs(y)));
export const maskTime = t => (typeof t === "string" ? t.replace(/^(motion \d+: compiled, .*?, build )[0-9.]+( ms)/, "$1#$2") : t);

function diff(a, b, path, out, max = 8) {
	if (out.length >= max) return;
	const na = asNum(a), nb = asNum(b);
	if (na !== undefined || nb !== undefined) { if (na === undefined || nb === undefined || !near(na, nb)) out.push({ path, a, b }); return; }
	if (a === null || b === null || typeof a !== "object" || typeof b !== "object") { if (a !== b) out.push({ path, a, b }); return; }
	if (Array.isArray(a) !== Array.isArray(b)) { out.push({ path, a: Array.isArray(a) ? "array" : "object", b: Array.isArray(b) ? "array" : "object" }); return; }
	if (Array.isArray(a)) {
		if (a.length !== b.length) out.push({ path, a: `length ${a.length}`, b: `length ${b.length}` });
		for (let i = 0; i < Math.min(a.length, b.length); i++) diff(a[i], b[i], `${path}/${i}`, out, max);
		return;
	}
	const ka = Object.keys(a), kb = Object.keys(b), only = ka.filter(k => !(k in b)), extra = kb.filter(k => !(k in a));
	if (only.length || extra.length) out.push({ path, a: `keys only here: ${only.join(",")}`, b: `keys only here: ${extra.join(",")}` });
	for (const k of ka) if (k in b) diff(a[k], b[k], `${path}/${k}`, out, max);
}

/** PORT-FULL.md 4 on two decoded images of one size: { pass, within8, mean } (shares of pixels and of 255). */
export function pictureMeasure(x, y) {
	let ok = 0, sum = 0; const n = x.width * x.height;
	for (let i = 0; i < n; i++) { const d = Math.max(Math.abs(x.rgba[i * 4] - y.rgba[i * 4]), Math.abs(x.rgba[i * 4 + 1] - y.rgba[i * 4 + 1]), Math.abs(x.rgba[i * 4 + 2] - y.rgba[i * 4 + 2])); if (d <= 8) ok++; sum += d; }
	const within8 = ok / n, mean = sum / n;
	return { pass: within8 >= 0.99 && mean <= 2, within8, mean };
}

const mode = existsSync(join(A, "seq")) ? "seq" : "pairs";
const ia = JSON.parse(readFileSync(join(A, "index.json"), "utf8")), ib = new Map(JSON.parse(readFileSync(join(B, "index.json"), "utf8")).map(r => [r.k, r]));
const report = { tol, mode, same: 0, differ: 0, missing: 0, imageNear: 0, records: [] };
for (const r of ia) {
	if (!ib.has(r.k)) { report.missing++; report.records.push({ k: r.k, id: r.id, missing: true }); continue; }
	const x = JSON.parse(readFileSync(join(A, mode, `${r.k}.json`), "utf8")), y = JSON.parse(readFileSync(join(B, mode, `${r.k}.json`), "utf8")), out = [];
	let near = 0;
	if (mode === "seq") {
		const ca = x.calls ?? [], cb = y.calls ?? [];
		if (x.id !== y.id) out.push({ path: "/id", a: x.id, b: y.id });
		if (ca.length !== cb.length) out.push({ path: "/calls", a: `length ${ca.length}`, b: `length ${cb.length}` });
		for (let n = 0; n < Math.min(ca.length, cb.length); n++) {
			const { images: ia2 = [], text: ta, ...ra } = ca[n], { images: ib2 = [], text: tb, ...rb } = cb[n];
			if (maskTime(ta) !== maskTime(tb)) out.push({ path: `/calls/${n}/text`, a: firstDiff(maskTime(ta), maskTime(tb)), b: "" });
			diff(ra, rb, `/calls/${n}`, out);
			if (ia2.length !== ib2.length) { out.push({ path: `/calls/${n}/images`, a: `count ${ia2.length}`, b: `count ${ib2.length}` }); continue; }
			ia2.forEach((p, i) => {
				const q = ib2[i];
				if (p.width !== q.width || p.height !== q.height) return out.push({ path: `/calls/${n}/images/${i}`, a: `${p.width}x${p.height}`, b: `${q.width}x${q.height}` });
				if (p.rgba === q.rgba) return;
				const fa = join(A, "img", p.png), fb = join(B, "img", q.png);
				if (!existsSync(fa) || !existsSync(fb)) return out.push({ path: `/calls/${n}/images/${i}`, a: p.rgba, b: q.rgba });
				const m = pictureMeasure(decodePng(readFileSync(fa)), decodePng(readFileSync(fb)));
				if (m.pass) near++; else out.push({ path: `/calls/${n}/images/${i}`, a: `within 8: ${(m.within8 * 100).toFixed(3)} %`, b: `mean ${m.mean.toFixed(3)}` });
			});
		}
	} else diff(x, y, "", out);
	report.imageNear += near;
	if (out.length) { report.differ++; report.records.push({ k: r.k, id: r.id, diffs: out }); } else report.same++;
}
if (!subset) report.missing += [...ib.keys()].filter(k => !ia.some(r => r.k === k)).length; // --subset: a holds part of b's records
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
console.log(`${mode} ${ia.length}: same ${report.same}, different ${report.differ}, missing ${report.missing} (tol ${tol}; images same by the picture measure, not by pixels: ${report.imageNear})`);
for (const p of report.records.slice(0, show)) console.log(`${p.k} ${p.id}: ${p.missing ? "missing in b" : p.diffs.map(d => `${d.path} a=${JSON.stringify(d.a)?.slice(0, 100)} b=${JSON.stringify(d.b)?.slice(0, 100)}`).join(" | ")}`);
process.exit(report.differ || report.missing ? 1 : 0);

function firstDiff(a, b) {
	if (typeof a !== "string" || typeof b !== "string") return `${typeof a} / ${typeof b}`;
	let i = 0; while (i < a.length && a[i] === b[i]) i++;
	const line = a.slice(0, i).split("\n").length;
	return `line ${line}: ${JSON.stringify(a.slice(Math.max(0, i - 30), i + 50))} vs ${JSON.stringify(b.slice(Math.max(0, i - 30), i + 50))}`;
}
