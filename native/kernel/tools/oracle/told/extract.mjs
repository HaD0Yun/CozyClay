#!/usr/bin/env node
// The motion tool's call sequences of the recorded writer runs, for the told oracle (oracle-compile.mjs): from every
// writer-agent-*.json under a recorded-runs folder, the arguments of each call of the motion tool in order (scene,
// spec, edit, look), the variant, the switched-off features and the look's body. Nothing else is read. The writer's own
// words are dropped: a call's report, missing and install fields are kept only as present (a fixed placeholder word,
// or the boolean as written), since the tool reads only whether a report is there (placed.mjs reportTaken).
// Not kept, because the record does not hold them: the drawn shapes a Studio gave (only their ids are recorded), and the
// kept motion of a run that started from one (such runs are left out, counted).
//   node extract.mjs <recorded-runs dir> <out.jsonl>
// Prints counts only. Paths whose name holds "requests" or "req-", and folders named rows*, are not entered.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const [ROOT, OUT] = process.argv.slice(2).map(p => resolve(p));
if (!ROOT || !OUT) { console.error("usage: node extract.mjs <recorded-runs dir> <out.jsonl>"); process.exit(2); }
const NEVER = n => /requests|req-/.test(n);
const logs = [];
(function walk(d) {
	for (const n of readdirSync(d).sort()) {
		if (NEVER(n) || n.startsWith(".")) continue;
		const p = join(d, n);
		let st; try { st = statSync(p); } catch { continue; }
		if (st.isDirectory()) { if (/^rows/.test(n) || (d === ROOT && n === "trees") || n === "node_modules") continue; walk(p); }
		else if (/^writer-agent-.*\.json$/.test(n)) logs.push(p);
	}
})(ROOT);

const isObject = v => v !== null && typeof v === "object" && !Array.isArray(v);
const PLACEHOLDER = { report: "report", missing: "missing" };
const seen = new Map(), out = [];
const count = { logs: logs.length, unreadable: 0, noCalls: 0, kept: 0, sequences: 0, duplicates: 0, calls: 0 };
const argKeys = new Map(), tally = k => argKeys.set(k, (argKeys.get(k) ?? 0) + 1);
for (const l of logs) {
	let j; try { j = JSON.parse(readFileSync(l, "utf8")); } catch { count.unreadable++; continue; }
	const shots = (j.transcript ?? []).flatMap(t => (Array.isArray(t?.shots) ? t.shots : []));
	if (!shots.length) { count.noCalls++; continue; }
	if ((j.calls?.shots ?? []).some(s => s?.kept === true)) { count.kept++; continue; }
	const calls = shots.map(s => {
		const a = isObject(s.arguments) ? s.arguments : {}, c = {};
		for (const [k, v] of Object.entries(a)) {
			tally(k);
			if (k === "scene" || k === "spec" || k === "edit" || k === "look") c[k] = v;
			else if (k in PLACEHOLDER) c[k] = typeof v === "string" ? (v.trim() ? PLACEHOLDER[k] : "") : v === null ? null : PLACEHOLDER[k];
			else if (k === "install") c[k] = typeof v === "boolean" || v === null ? v : "install";
		}
		return c;
	});
	const rec = { variant: typeof j.variant === "string" ? j.variant : "base", off: Array.isArray(j.off) ? j.off.filter(x => typeof x === "string") : [], body: typeof j.body === "number" ? j.body : null, calls };
	const key = createHash("sha256").update(JSON.stringify(rec)).digest("hex");
	const id = relative(ROOT, l).replace("/raw/", "/");
	if (seen.has(key)) { count.duplicates++; seen.get(key).same.push(id); continue; }
	const row = { id, same: [], ...rec };
	seen.set(key, row); out.push(row);
	count.sequences++; count.calls += calls.length;
}
writeFileSync(OUT, out.map(r => JSON.stringify(r)).join("\n") + "\n");
console.log(JSON.stringify(count));
console.log(JSON.stringify(Object.fromEntries([...argKeys].sort())));
