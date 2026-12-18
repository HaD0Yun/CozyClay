#!/usr/bin/env node
// Lane bind-panels: the switch-on page's commits measured (panels-record.mjs --kernel-view output). Per change after
// load: the viewport session's document after view.commit against the page's stores' document in the same page
// (PORT-FULL.md line 6: numbers within 1e-5 relative, key sets, strings, booleans and null exactly; key order not
// compared), the session's selection and history against the page's, and the editor and active cameras. With a
// switch-off reference (the same recorder without --kernel-view), also the switch-on page's document against it.
//
//   node panels-compare.mjs <switch-on dir> [<switch-off dir>] [--report file.json]
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : null; };
const [onDir, offDir] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const reportFile = opt("--report");
const tol = 1e-5;

/** First difference between x and y as { path, a, b }, or null (tools/oracle/screen/compare.mjs's rule). */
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
	const kx = Object.keys(x).filter(k => x[k] !== undefined).sort(), ky = Object.keys(y).filter(k => y[k] !== undefined).sort();
	if (kx.join("\u0000") !== ky.join("\u0000")) return { path: `${path}{keys}`, a: kx.filter(k => !ky.includes(k)), b: ky.filter(k => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`); if (d) return d; }
	return null;
}
/** A difference's place without record ids and indices, to count kinds. */
const kindOf = (d) => d.path.replace(/\[\d+\]/g, "[]").replace(/\.(objects|characters|shots)\[\]\.[^.{]+/, ".$1[].field");
const short = (v) => { const t = JSON.stringify(v); return t && t.length > 80 ? `${t.slice(0, 80)}...` : t; };

const names = readdirSync(onDir).filter(n => n.endsWith(".json") && !n.startsWith("log-")).sort();
const count = { projects: 0, steps: 0, errors: 0, doc: 0, selection: 0, history: 0, editor: 0, active: 0, offDoc: 0, offCompared: 0 };
const kinds = {}, offKinds = {}, how = {}, rows = [], commitMs = [], bridgeMs = [];
for (const n of names) {
	const on = JSON.parse(readFileSync(join(onDir, n), "utf8"));
	const off = offDir && existsSync(join(offDir, n)) ? JSON.parse(readFileSync(join(offDir, n), "utf8")) : null;
	count.projects++;
	for (const ms of on.bridgeSync ?? []) bridgeMs.push(ms);
	on.steps.forEach((step, i) => {
		count.steps++;
		const k = step.kernel;
		if (!k || k.error || !k.state) { count.errors++; rows.push(`${on.id} ${step.change}: ${k?.error ?? "no answer"}`); kinds.error = (kinds.error ?? 0) + 1; return; }
		how[k.how] = (how[k.how] ?? 0) + 1;
		if (typeof step.commitMs === "number") commitMs.push(step.commitMs);
		const page = step.state, session = k.state;
		const d = diff(session.doc, page.doc, "doc");
		if (!d) count.doc++;
		else { const kk = `${step.change} ${kindOf(d)}`; kinds[kk] = (kinds[kk] ?? 0) + 1; rows.push(`${on.id} ${step.change} (${k.how}): ${d.path} session ${short(d.a)} page ${short(d.b)}`); }
		if (!diff(session.selection, page.selection)) count.selection++; else kinds[`${step.change} selection`] = (kinds[`${step.change} selection`] ?? 0) + 1;
		if (!diff(session.history, page.history)) count.history++; else kinds[`${step.change} history`] = (kinds[`${step.change} history`] ?? 0) + 1;
		if (!diff(session.cameras?.editor, page.cameras?.editor)) count.editor++; else kinds[`${step.change} editor camera`] = (kinds[`${step.change} editor camera`] ?? 0) + 1;
		if (!diff(session.cameras?.active, page.cameras?.active)) count.active++; else kinds[`${step.change} active camera`] = (kinds[`${step.change} active camera`] ?? 0) + 1;
		const ref = off?.steps?.[i];
		if (ref && ref.change === step.change) {
			count.offCompared++;
			const o = diff(page.doc, ref.state.doc, "doc");
			if (!o) count.offDoc++; else { const kk = `${step.change} ${kindOf(o)}`; offKinds[kk] = (offKinds[kk] ?? 0) + 1; }
		}
	});
}
const median = (xs) => { const s = [...xs].sort((a, b) => a - b); return s.length ? s[Math.floor(s.length / 2)] : null; };
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const report = { count, how, kinds, offKinds, commitMs: { n: commitMs.length, median: median(commitMs), total: sum(commitMs) }, bridgeSyncMs: { n: bridgeMs.length, median: median(bridgeMs), total: sum(bridgeMs) }, rows: rows.slice(0, 200) };
console.log(`bind-panels page: projects ${count.projects}, steps ${count.steps}; session doc = page doc ${count.doc}, selection ${count.selection}, history ${count.history}, editor camera ${count.editor}, active camera ${count.active}; errors ${count.errors}`);
if (offDir) console.log(`switch-on page doc = switch-off page doc: ${count.offDoc} of ${count.offCompared}; differences ${JSON.stringify(offKinds)}`);
console.log(`how ${JSON.stringify(how)}; differences ${JSON.stringify(kinds)}`);
console.log(`commit in the page (read the page's document + view.commit), ms: median ${report.commitMs.median}, total ${report.commitMs.total} over ${commitMs.length}; the page's kernel bridge sync, ms: median ${report.bridgeSyncMs.median} over ${bridgeMs.length}`);
for (const r of rows.slice(0, 20)) console.log(`  ${r}`);
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
