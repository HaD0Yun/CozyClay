#!/usr/bin/env node
// Writes cc-pose's module files from the JS sources and the selected traces: for each module of the port list, a file
// src/m/<rust name>.rs with a typed stub (todo!) per exported function (parameter names from the JS, types from the
// values the traces saw: f64, bool, &str, V3, Q, M4 where every sample agrees, &TVal otherwise; the result likewise,
// TVal otherwise) and its adapter (ADAPTERS), src/m/mod.rs (MODULES) and tests/traces.rs (one test per module).
// A module file that exists is left alone unless --force.
// Usage: node stubs.mjs <repo root> <traces dir> <port list json> <crate dir> [--force]
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [rootDir, tracesDir, listFile, crateDir] = process.argv.slice(2).filter(a => !a.startsWith("--"));
const force = process.argv.includes("--force");
const list = JSON.parse(readFileSync(listFile, "utf8")); // [{ module, lane, lines }]
export const rustName = (rel) => rel.replace(/\.(m?js|jsx)$/, "").replace(/[^A-Za-z0-9]+/g, "_").toLowerCase();
const KEYWORDS = new Set(["as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try"]);
const snake = (name) => { const s = name.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2").replace(/[^A-Za-z0-9_]/g, "_").toLowerCase(); return KEYWORDS.has(s) ? `${s}_` : /^[0-9]/.test(s) ? `_${s}` : s; };

/** Exported functions of a JS source with their parameter names (destructured ones named arg<i>). */
function exportsOf(text) {
	const out = [];
	const params = (src) => {
		let depth = 0, cur = "", parts = [];
		for (const ch of src) { if ("([{".includes(ch)) depth++; if (")]}".includes(ch)) depth--; if (ch === "," && depth === 0) { parts.push(cur); cur = ""; } else cur += ch; }
		if (cur.trim()) parts.push(cur);
		return parts.map((p, i) => { const m = /^\s*(?:\.\.\.)?([A-Za-z_$][\w$]*)\s*(=|$)/.exec(p); return m ? m[1] : `arg${i}`; });
	};
	const grab = (from) => { let depth = 0, i = from; for (; i < text.length; i++) { if (text[i] === "(") depth++; else if (text[i] === ")" && --depth === 0) break; } return text.slice(from + 1, i); };
	for (const m of text.matchAll(/^export (?:async )?function\*? ?([A-Za-z_$][\w$]*)\s*\(/gm)) out.push({ name: m[1], params: params(grab(m.index + m[0].length - 1)) });
	for (const m of text.matchAll(/^export (?:const|let) ([A-Za-z_$][\w$]*) = (async )?(function\s*\w*\s*\(|\(|([A-Za-z_$][\w$]*) =>)/gm)) {
		if (m[4]) out.push({ name: m[1], params: [m[4]] });
		else out.push({ name: m[1], params: params(grab(m.index + m[0].length - 1)) });
	}
	for (const m of text.matchAll(/^export \{([^}]*)\};?\s*$/gm)) for (const part of m[1].split(",")) {
		const local = part.trim().split(/\s+as\s+/)[0].trim(), name = part.trim().split(/\s+as\s+/).at(-1).trim();
		if (!local || out.some(e => e.name === name)) continue;
		const f = new RegExp(`^(?:async )?function\\*? ?${local}\\s*\\(`, "m").exec(text), c = new RegExp(`^const ${local} = (async )?(function\\s*\\w*\\s*\\(|\\(|([A-Za-z_$][\\w$]*) =>)`, "m").exec(text);
		if (f) out.push({ name, params: params(grab(f.index + f[0].length - 1)) });
		else if (c) out.push({ name, params: c[3] ? [c[3]] : params(grab(c.index + c[0].length - 1)) });
	}
	return out;
}
const kindOf = (v) => v === null ? "null" : Array.isArray(v) ? "array" : typeof v === "object" ? (v.$ === "u" ? "undefined" : v.$ === "n" ? "number" : v.$ ? `$${v.$}` : "object") : typeof v;
const TYPE = { number: ["f64", "num"], boolean: ["bool", "boolean"], string: ["&str", "string"], $v3: ["V3", "v3"], $q: ["Q", "quat"], $m4: ["M4", "m4"] };
function typeFor(kinds) {
	const set = [...new Set(kinds)];
	if (set.length === 1 && TYPE[set[0]]) return TYPE[set[0]];
	return null;
}
mkdirSync(join(crateDir, "src", "m"), { recursive: true });
const mods = [];
for (const { module, lane } of list) {
	const name = rustName(module);
	mods.push({ module, name, lane });
	const file = join(crateDir, "src", "m", `${name}.rs`);
	if (existsSync(file) && !force) continue;
	const text = readFileSync(join(rootDir, "src", module), "utf8");
	const lines = text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
	const fns = exportsOf(text);
	const traced = existsSync(join(tracesDir, module)) ? readdirSync(join(tracesDir, module)).filter(n => n.endsWith(".json")).map(n => n.replace(/\.json$/, "")) : [];
	const body = [], adapters = [];
	for (const fn of fns) {
		let samples = [];
		if (traced.includes(fn.name)) samples = JSON.parse(readFileSync(join(tracesDir, module, `${fn.name}.json`), "utf8")).samples;
		const argTypes = fn.params.map((p, i) => typeFor(samples.map(s => kindOf(s.args?.[i]))));
		const retType = typeFor(samples.filter(s => !s.thrown).map(s => kindOf(s.ret)));
		const rs = snake(fn.name);
		const names = []; for (const p of fn.params) { let n = snake(p); while (names.includes(n)) n = `${n}_`; names.push(n); }
		const sig = fn.params.map((p, i) => `${names[i]}: ${argTypes[i]?.[0] ?? "&TVal"}`).join(", ");
		const ret = retType && retType[0] !== "&str" ? retType[0] : "TVal";
		body.push(`/// \`${fn.name}\` (${module}).${samples.length ? ` Traced: ${samples.length} samples.` : " Not traced: no run reached it."}`);
		body.push(`pub fn ${rs}(${sig}) -> ${ret} {\n\ttodo!("${module} ${fn.name}")\n}\n`);
		if (samples.length) {
			const call = fn.params.map((p, i) => { const t = argTypes[i]; return t ? `trace::${t[1]}(c.arg(${i}))` : `c.arg(${i})`; }).join(", ");
			const wrap = ret === "TVal" ? `${rs}(${call})` : `trace::to_tval(${rs}(${call}))`;
			adapters.push(`\t("${fn.name}", |c: &mut Call| -> Res<TVal> { Ok(${wrap}) }),`);
		}
	}
	const head = `//! Port of \`src/${module}\` (${lines} lines at 7ce50923), lane ${lane}. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
`;
	writeFileSync(file, `${head}\n${body.join("\n")}\n/// The trace adapters: each runs one function on a recorded call (src/trace.rs).\npub const ADAPTERS: &[(&str, trace::Adapter)] = &[\n${adapters.join("\n")}\n];\n`);
}
writeFileSync(join(crateDir, "src", "m", "mod.rs"), `//! One file per JS module of the pose group (PORT-pose.md, the lane table). Generated by tools/oracle/pose/stubs.mjs.
${mods.map(m => `pub mod ${m.name};`).join("\n")}

/// (the module's path under src/, its Rust module name, its trace adapters)
pub const MODULES: &[(&str, &str, &[(&str, crate::trace::Adapter)])] = &[
${mods.map(m => `\t("${m.module}", "${m.name}", ${m.name}::ADAPTERS),`).join("\n")}
];
`);
writeFileSync(join(crateDir, "tests", "traces.rs"), `//! The trace check, one test per module (src/trace.rs):
//!   CC_POSE_TRACES=<traces dir> cargo test -j 2 -p cc-pose --test traces -- --exact <rust module name>
//! prints \`<module>: F traced functions, P of N samples pass (S not ported)\` and passes when all N pass.
use cc_pose::trace::check_module;
use std::path::PathBuf;

fn check(module: &str) {
	let Some(dir) = std::env::var_os("CC_POSE_TRACES").map(PathBuf::from) else {
		eprintln!("CC_POSE_TRACES is not set: no traces to check");
		return;
	};
	let (_, _, adapters) = cc_pose::m::MODULES.iter().find(|(m, _, _)| *m == module).expect("module in the list");
	let r = check_module(&dir, module, adapters);
	println!("{module}: {} traced functions, {} of {} samples pass ({} not ported)", r.functions, r.pass, r.samples, r.not_ported);
	for d in r.differ.iter().take(20) {
		println!("  differ: {d}");
	}
	assert_eq!(r.pass, r.samples, "{module}: not every sample passes");
}
${mods.map(m => `#[test]\nfn ${m.name}() {\n\tcheck("${m.module}");\n}`).join("\n")}
`);
console.log(JSON.stringify({ modules: mods.length }));
