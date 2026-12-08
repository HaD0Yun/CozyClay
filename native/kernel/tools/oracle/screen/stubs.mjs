// Writes the per-module stub files of crates/cc-view (one Rust file per JS module, in its lane's folder): a header
// naming the JS file, its line count and lane, and one stub per export (a number constant as a constant, everything
// else a function over JS values that a lane retypes as it ports). A file that exists is left alone without --force.
// Usage: node stubs.mjs <repo root> [--force]
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { LANES } from "./lanes.mjs";

const root = resolve(process.argv[2] ?? ".");
const force = process.argv.includes("--force");
const crate = join(root, "native/kernel/crates/cc-view/src");
const snake = (name) => name.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2").toLowerCase().replace(/^_/, "");
const RUST_WORDS = new Set(["move", "type", "ref", "fn", "mod", "use", "self", "match", "loop", "box", "impl", "where", "in", "as", "const", "static", "struct", "enum", "trait", "crate", "super", "dyn", "let", "mut", "pub", "return", "true", "false", "override", "final"]);
const ident = (name) => (RUST_WORDS.has(name) ? `r#${name}` : name);

function exportsOf(text) {
	const out = [];
	const seen = new Set();
	const add = (name, kind, value = null) => { if (!seen.has(name)) { seen.add(name); out.push({ name, kind, value }); } };
	for (const m of text.matchAll(/^export\s+(?:default\s+)?(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)/gm)) add(m[1], /^[A-Z]/.test(m[1]) ? "component" : "function");
	for (const m of text.matchAll(/^export\s+(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*([^\n;]*)/gm)) {
		const v = m[2].trim();
		if (/^-?\d[\d_]*(\.\d+)?(e-?\d+)?$/i.test(v)) add(m[1], "number", v.replace(/_/g, ""));
		else if (/^\(?[\w\s,{}=[\].]*\)?\s*=>/.test(v) || /^function/.test(v) || /^async/.test(v)) add(m[1], /^[A-Z]/.test(m[1]) && !/^[A-Z0-9_]+$/.test(m[1]) ? "component" : "function");
		else add(m[1], "value");
	}
	for (const m of text.matchAll(/^export\s*\{([^}]*)\}\s*(?:from\s*["'][^"']+["'])?/gm)) {
		for (const part of m[1].split(",").map(s => s.trim()).filter(Boolean)) { const name = part.split(/\s+as\s+/).pop(); add(name, /^[A-Z][a-z]/.test(name) ? "component" : /^[A-Z0-9_]+$/.test(name) ? "value" : "function"); }
	}
	return out;
}

function fileFor(lane, module, taken) {
	let base = module.replace(/^.*\//, "").replace(/\.(jsx|js|mjs)$/, "").replace(/-/g, "_");
	if (taken.has(base)) base = `${base}_draw`;
	taken.add(base);
	return `${base}.rs`;
}

const written = [];
for (const [lane, spec] of Object.entries(LANES)) {
	const dir = join(crate, lane);
	mkdirSync(dir, { recursive: true });
	const taken = new Set(), mods = [];
	for (const module of spec.modules) {
		const text = readFileSync(join(root, "src", module), "utf8");
		const lines = text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
		const file = fileFor(lane, module, taken);
		mods.push({ file, module, lines });
		const path = join(dir, file);
		if (existsSync(path) && !force) continue;
		const ex = exportsOf(text);
		const part = spec.part?.[module] ? `\n//!\n//! Part ported here: ${spec.part[module]}.` : "";
		const body = ex.map(({ name, kind, value }) => {
			const rust = kind === "number" || kind === "value" ? name.toUpperCase().replace(/[^A-Z0-9_]/g, "_") : snake(name);
			if (kind === "number") return `/// JS \`${name}\`.\npub const ${ident(rust)}: f64 = ${value.includes(".") || value.includes("e") ? value : `${value}.0`};\n`;
			if (kind === "value") return `/// JS \`${name}\` (a value; typed when ported).\n#[allow(non_snake_case)]\npub fn ${ident(rust.toLowerCase())}() -> Value {\n\ttodo!("screen-${lane}: src/${module} ${name}")\n}\n`;
			if (kind === "component") return `/// JS component \`${name}\`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.\npub fn ${ident(snake(name))}(_props: &Value) -> Value {\n\ttodo!("screen-${lane}: src/${module} ${name}")\n}\n`;
			return `/// JS \`${name}\`.\npub fn ${ident(rust)}(_args: &[Value]) -> Value {\n\ttodo!("screen-${lane}: src/${module} ${name}")\n}\n`;
		}).join("\n");
		writeFileSync(path, `//! Port of \`src/${module}\` (${lines} lines at 251d40bb), lane screen-${lane}. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.${part}
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in \`mod.rs\` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;
${ex.length ? `\n${body}` : "\n// The module exports nothing the screen calls by name: it is ported as the lane's entry points use it.\n"}`);
		written.push(path);
	}
	for (const [file, what] of Object.entries(spec.extra ?? {})) {
		const path = join(dir, file);
		mods.push({ file, module: null, what });
		if (existsSync(path) && !force) continue;
		writeFileSync(path, `//! ${what}. Lane screen-${lane} (PORT-screen.md).\n#![allow(dead_code, unused_imports)]\n\nuse cc_doc::json::Value;\n`);
		written.push(path);
	}
	writeFileSync(join(root, "native/kernel/tools/oracle/screen", `modules-${lane}.txt`), mods.map(m => `${m.file}\t${m.module ?? "-"}\t${m.lines ?? "-"}`).join("\n") + "\n");
}
console.log(`stubs written: ${written.length}`);
