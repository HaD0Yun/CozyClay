#!/usr/bin/env node
// The pose oracle's comparer: two runs (the JS against itself, or the port against the JS), session by session and
// step by step (sessions/<id>.json: receipts, documents, editor state, bones), and module traces sample by sample
// (<traces dir>/<module>/<function>.json, matched by their inputs).
// "The same": numbers |a - b| <= 1e-5 * max(1, |a|, |b|), NaN only with NaN, infinities exactly; strings, booleans,
// null exactly; objects the same key set (key order not compared); arrays the same length, item by item; ids the JS
// draws at random by first appearance (canonicalIds); handle positions only while Pose mode is on. Encoded
// values ({"$": ...}, trace-hook.js) compare as their fields. A cut sample compares only where both sides have it.
//   node compare.mjs sessions <run a> <run b> [--report <file>] [--skip editor.history]
//   node compare.mjs traces <traces a> <traces b> [--report <file>]
// Exit 0 when every pair is the same.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const [mode, a, b] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const reportFile = argv.includes("--report") ? argv[argv.indexOf("--report") + 1] : null;
const TOL = 1e-5;
export function same(x, y, path = "$") {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : `${path}: ${x} vs ${y}`;
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : `${path}: ${x} vs ${y}`;
		return Math.abs(x - y) <= TOL * Math.max(1, Math.abs(x), Math.abs(y)) ? null : `${path}: ${x} vs ${y}`;
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : `${path}: ${JSON.stringify(x)?.slice(0, 80)} vs ${JSON.stringify(y)?.slice(0, 80)}`;
	if (Array.isArray(x) !== Array.isArray(y)) return `${path}: array vs object`;
	if (Array.isArray(x)) {
		if (x.length !== y.length) return `${path}: length ${x.length} vs ${y.length}`;
		for (let i = 0; i < x.length; i++) { const d = same(x[i], y[i], `${path}[${i}]`); if (d) return d; }
		return null;
	}
	if (x.$ === "cut" || y.$ === "cut") return null;
	const kx = Object.keys(x).filter(k => x[k] !== undefined).sort(), ky = Object.keys(y).filter(k => y[k] !== undefined).sort();
	if (kx.join("\u0000") !== ky.join("\u0000")) return `${path}: keys ${kx.filter(k => !ky.includes(k)).join(",")} | ${ky.filter(k => !kx.includes(k)).join(",")}`;
	for (const k of kx) { const d = same(x[k], y[k], `${path}.${k}`); if (d) return d; }
	return null;
}
// Ids the JS draws at random (domains/motion/fix-islands.js newId "fix-" + 6 base-36 characters, Math.random; a
// take's resourceId, crypto.randomUUID) are compared by where they first appear: each side's are renamed in the order
// met, so the same id stays the same and a port that draws its own ids is held to the same structure.
const RANDOM_ID = /^(fix-[0-9a-z]{1,6}|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/;
export function canonicalIds(value) {
	const names = new Map();
	const walk = (v) => {
		if (typeof v === "string") { if (!RANDOM_ID.test(v)) return v; if (!names.has(v)) names.set(v, `<random ${names.size}>`); return names.get(v); }
		if (Array.isArray(v)) return v.map(walk);
		if (v && typeof v === "object") { const o = {}; for (const k of Object.keys(v)) o[k] = walk(v[k]); return o; }
		return v;
	};
	return walk(value);
}
const strip = (v, skip) => { for (const p of skip) { const parts = p.split("."); let o = v; for (const q of parts.slice(0, -1)) o = o?.[q]; if (o && typeof o === "object") delete o[parts.at(-1)]; } return v; };

if (import.meta.url === `file://${process.argv[1]}`) {
	const skip = argv.flatMap((x, i) => argv[i - 1] === "--skip" ? [x] : []);
	const rows = [];
	if (mode === "sessions") {
		const names = new Set([...readdirSync(join(a, "sessions")), ...readdirSync(join(b, "sessions"))]);
		for (const name of [...names].sort()) {
			const fa = join(a, "sessions", name), fb = join(b, "sessions", name);
			if (!existsSync(fa) || !existsSync(fb)) { rows.push({ id: name, missing: existsSync(fa) ? "b" : "a" }); continue; }
			const sa = canonicalIds(JSON.parse(readFileSync(fa, "utf8"))), sb = canonicalIds(JSON.parse(readFileSync(fb, "utf8")));
			let diff = same(sa.setup, sb.setup, "setup"), step = null;
			if (!diff && sa.steps.length !== sb.steps.length) diff = `steps ${sa.steps.length} vs ${sb.steps.length}`;
			for (let i = 0; !diff && i < sa.steps.length; i++) {
				const x = structuredClone(sa.steps[i]), y = structuredClone(sb.steps[i]);
				for (const s of [x, y]) if (s.state) strip(s.state, skip);
				// handle positions only while Pose mode is on (after leaving it, the hook answers until React unmounts them)
				if (x.state?.editor && y.state?.editor && !x.state.editor.ikMode && !y.state.editor.ikMode) { delete x.state.editor.handles; delete y.state.editor.handles; }
				diff = same(x, y, `steps[${i}]`); if (diff) step = `${i} ${sa.steps[i].kind}`;
			}
			rows.push({ id: name.replace(/\.json$/, ""), same: !diff, steps: sa.steps.length, ...(diff ? { step, diff } : {}) });
		}
	} else if (mode === "traces") {
		const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(join(dir, e.name)) : e.name.endsWith(".json") && e.name !== "index.json" ? [join(dir, e.name)] : []);
		for (const fa of walk(a)) {
			const rel = fa.slice(a.length + 1), fb = join(b, rel);
			if (!existsSync(fb)) { rows.push({ id: rel, missing: "b" }); continue; }
			// samples are matched by their inputs (the same arguments, binaries by content): a function given the same
			// inputs on two runs must answer the same (which call of a run it was depends on the page's frame timing)
			const ta = JSON.parse(readFileSync(fa, "utf8")), tb = JSON.parse(readFileSync(fb, "utf8"));
			const resolve = (u, bins) => JSON.parse(JSON.stringify(u), (k, v) => (v && typeof v === "object" && (v.$ === "bin" || v.$ === "str") ? { $: v.$, n: v.n, data: bins[v.id] ?? null } : v));
			const inputKey = (u, bins) => JSON.stringify(canonicalIds(resolve(u.args, bins)));
			const byInput = new Map(tb.samples.map(t => [inputKey(t, tb.bins), t]));
			let matched = 0, differ = [];
			for (const s of ta.samples) {
				const t = byInput.get(inputKey(s, ta.bins)); if (!t) continue;
				matched++;
				const pick = (u, bins) => canonicalIds(resolve({ ret: u.ret, thrown: u.thrown, after: u.after, subs: u.subs }, bins));
				const d = same(pick(s, ta.bins), pick(t, tb.bins), s.source);
				if (d) differ.push(d);
			}
			rows.push({ id: rel, samples: ta.samples.length, matched, same: !differ.length, ...(differ.length ? { differ: differ.length, first: differ[0] } : {}) });
		}
	} else { console.error("usage: node compare.mjs sessions|traces <a> <b> [--report file] [--skip path]"); process.exit(2); }
	const summary = { mode, pairs: rows.length, ...(mode === "traces" ? { samples: rows.reduce((n, r) => n + (r.samples ?? 0), 0), matched: rows.reduce((n, r) => n + (r.matched ?? 0), 0) } : {}), same: rows.filter(r => r.same).length, differ: rows.filter(r => r.same === false).length, missing: rows.filter(r => r.missing).length };
	if (reportFile) writeFileSync(reportFile, JSON.stringify({ summary, rows }, null, 1));
	console.log(JSON.stringify(summary));
	for (const r of rows.filter(r => !r.same).slice(0, 20)) console.log(JSON.stringify(r).slice(0, 400));
	process.exit(summary.differ || summary.missing ? 1 : 0);
}
