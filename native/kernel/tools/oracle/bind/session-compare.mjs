#!/usr/bin/env node
// The page list's measure (lane page-session): the session's whole draw (`view.draw`, cc-view Studio::draw: the
// document's items with the editor furniture where the scene's traverse meets it) against the JS viewport's draw of
// the same moment, item by item, by PORT-FULL.md line 1 (numbers within 1e-5 relative; strings, booleans, null and key
// sets exactly).
//
// The session writes the document's materials as their type only (the scene lane's summary) and the furniture's
// materials whole: an item whose first material carries `color` is furniture, and is compared whole; a document item is
// compared without its materials (compare.mjs part `draw`). As the stage furniture's measure does (stage-compare.mjs),
// the laid-out box of a drei <Text> (browser fonts) is left out and a material whose depthTest the JS holds as the
// number 0 (React's reset of a removed prop) is read as true; both are counted.
//
//   node session-compare.mjs screen <js-a dir> <session-replay out>   the 87 screen cases: draws[] and steps[].draw
//   node session-compare.mjs shows <furniture corpus> <page-list out>  recorded shows: draw
//   [--report file.json]
import { readdirSync, readFileSync, writeFileSync, existsSync, statSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [mode, jsDir, rsDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const reportFile = opt("--report", null), tol = 1e-5;

function diff(x, y, path = "") {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : { path, a: x, b: y };
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : { path, a: x, b: y };
		return Math.abs(x - y) <= tol * Math.max(1, Math.abs(x), Math.abs(y)) ? null : { path, a: x, b: y };
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : { path, a: x, b: y };
	if (Array.isArray(x) !== Array.isArray(y)) return { path, a: "array/object", b: "object/array" };
	if (Array.isArray(x)) {
		if (x.length !== y.length) return { path: `${path}.length`, a: x.length, b: y.length };
		for (let i = 0; i < x.length; i++) { const d = diff(x[i], y[i], `${path}[${i}]`); if (d) return d; }
		return null;
	}
	const kx = Object.keys(x).filter((k) => x[k] !== undefined).sort(), ky = Object.keys(y).filter((k) => y[k] !== undefined).sort();
	if (kx.join("\0") !== ky.join("\0")) return { path: `${path}{keys}`, a: kx.filter((k) => !ky.includes(k)), b: ky.filter((k) => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`); if (d) return d; }
	return null;
}

let textBoxes = 0, resetDepthTest = 0;
const troika = (it) => (it.geometry?.attributes ?? []).includes("aTroikaGlyphBounds");
function strip(it, js) {
	let out = it;
	if (out.materials?.some((m) => m?.depthTest === 0)) { if (js) resetDepthTest++; out = { ...out, materials: out.materials.map((m) => (m?.depthTest === 0 ? { ...m, depthTest: true } : m)) }; }
	if (troika(out)) { if (js) textBoxes++; out = { ...out, geometry: { ...out.geometry, box: null } }; }
	return out;
}
const isFurniture = (it) => it?.materials?.[0] && "color" in it.materials[0];
const noMaterials = ({ materials, ...rest }) => rest;
const ownerKey = (it) => Object.keys(it.owner ?? {}).sort().join("+") || `layer${it.layers}`;

const count = { cases: 0, draws: 0, lengthDiffer: 0, furnitureDraws: 0, furnitureSame: 0, docSame: 0, furnitureCases: 0, furnitureCasesSame: 0, docCasesSame: 0, items: 0, furnitureItems: 0 };
const kinds = {}, examples = [];
const note = (key, ex) => { kinds[key] = (kinds[key] ?? 0) + 1; if (examples.filter((e) => e.key === key).length < 3) examples.push({ key, ...ex }); };

/** One draw pair; returns { furniture: bool|null (null: none drawn), doc: bool }. */
function compareDraw(js, rs, where) {
	count.draws++;
	const a = js?.items ?? [], b = rs?.items ?? [];
	const fur = b.filter(isFurniture).length;
	if (fur) count.furnitureDraws++;
	let furSame = true, docSame = true;
	if (a.length !== b.length) {
		// the document's items differ in number: the furniture is still compared, from the list's start (what mounts
		// before the document) and from its end (what mounts after)
		count.lengthDiffer++; note(`document: items.length`, { where, js: a.length, rust: b.length });
		let lead = 0; while (lead < b.length && isFurniture(b[lead])) lead++;
		let tail = 0; while (tail < b.length - lead && isFurniture(b[b.length - 1 - tail])) tail++;
		const pairs = [...Array(lead).keys()].map((i) => [i, i]).concat([...Array(tail).keys()].map((k) => [a.length - tail + k, b.length - tail + k]));
		for (const [i, j] of pairs) {
			count.furnitureItems++;
			const d = a[i] ? diff(strip(a[i], true), strip(b[j], false)) : { path: "missing" };
			if (d) { furSame = false; note(`furniture ${a[i] ? ownerKey(a[i]) : "?"}: ${d.path.replace(/\[\d+\]/g, "[]")}`, { where: `${where} item ${i}/${j}`, path: d.path, js: d.a, rust: d.b }); }
		}
		if (fur && furSame) count.furnitureSame++;
		return { furniture: fur ? furSame : null, doc: false };
	}
	for (let i = 0; i < a.length; i++) {
		count.items++;
		if (isFurniture(b[i])) {
			count.furnitureItems++;
			const d = diff(strip(a[i], true), strip(b[i], false));
			if (d) { furSame = false; note(`furniture ${ownerKey(a[i])}: ${d.path.replace(/\[\d+\]/g, "[]")}`, { where: `${where} item ${i}`, path: d.path, js: d.a, rust: d.b }); }
		} else {
			const d = diff(noMaterials(a[i]), noMaterials(b[i]));
			if (d) { docSame = false; note(`document: ${d.path.replace(/\[\d+\]/g, "[]")}`, { where: `${where} item ${i}`, path: d.path, js: JSON.stringify(d.a)?.slice(0, 80), rust: JSON.stringify(d.b)?.slice(0, 80) }); }
		}
	}
	for (const k of ["lights", "background", "fog"]) { const d = diff(js?.[k], rs?.[k]); if (d) { docSame = false; note(`document: ${k}`, { where }); } }
	if (fur && furSame) count.furnitureSame++;
	if (docSame) count.docSame++;
	return { furniture: fur ? furSame : null, doc: docSame };
}

function compareCase(pairs, where) {
	count.cases++;
	let anyFur = false, furOk = true, docOk = true;
	pairs.forEach(([a, b], n) => { const r = compareDraw(a, b, `${where}#${n}`); if (r.furniture !== null) { anyFur = true; furOk &&= r.furniture; } docOk &&= r.doc; });
	if (anyFur) { count.furnitureCases++; if (furOk) count.furnitureCasesSame++; }
	if (docOk) count.docCasesSame++;
}

if (mode === "screen") {
	for (const name of readdirSync(jsDir).filter((n) => n.endsWith(".json") && !n.startsWith("log-")).sort()) {
		if (!existsSync(join(rsDir, name))) continue;
		const x = JSON.parse(readFileSync(join(jsDir, name), "utf8")), y = JSON.parse(readFileSync(join(rsDir, name), "utf8"));
		const pairs = (x.draws ?? []).map((d, i) => [d, y.draws?.[i]]);
		(x.steps ?? []).forEach((s, i) => { if (s.draw) pairs.push([s.draw, y.steps?.[i]?.draw]); });
		compareCase(pairs, name);
	}
} else if (mode === "shows") {
	for (const doc of readdirSync(jsDir).filter((d) => statSync(join(jsDir, d)).isDirectory()).sort()) {
		for (const f of readdirSync(join(jsDir, doc)).filter((f) => f.endsWith(".json") && f !== "done.json").sort()) {
			const rf = join(rsDir, doc, f);
			if (!existsSync(rf)) continue;
			const x = JSON.parse(readFileSync(join(jsDir, doc, f), "utf8")), y = JSON.parse(readFileSync(rf, "utf8"));
			compareCase([[x.draw, y.draw]], `${doc}/${f}`);
		}
	}
} else { console.error("usage: node session-compare.mjs screen|shows <js> <rust> [--report f]"); process.exit(2); }

const report = { mode, count, textBoxesLeftOut: textBoxes, depthTestReset: resetDepthTest, kinds: Object.fromEntries(Object.entries(kinds).sort((p, q) => q[1] - p[1])), examples };
console.log(JSON.stringify({ count, textBoxesLeftOut: textBoxes, depthTestReset: resetDepthTest, kinds: report.kinds }, null, 1));
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
