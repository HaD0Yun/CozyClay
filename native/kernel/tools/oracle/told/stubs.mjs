#!/usr/bin/env node
// Writes the crate cc-told's module files: one Rust file per JS module of the told group (MODULES), with a typed stub
// (todo!) of each exported function the port covers, the JS's exported values named in its header, and for every sync
// function a trace adapter (cc_motion::trace: the sample's arguments in, the result out). A module file that exists is
// left alone unless --force. Also writes src/<folder>/mod.rs, src/lib.rs and tests/traces.rs.
//   node stubs.mjs <crate dir> [--tree <dir>] [--force]
// Parameters are JS values (cc_motion::js::JsVal) and results Res<JsVal>: a lane retypes a function only its own
// modules call; one another lane calls keeps its signature (PORT-told.md).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const argv = process.argv.slice(2), opt = (n, flag = false) => { const i = argv.indexOf(n); if (i < 0) return null; const v = flag ? true : argv[i + 1]; argv.splice(i, flag ? 1 : 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../../..")), force = opt("--force", true);
const [crate] = argv;
if (!crate) { console.error("usage: node stubs.mjs <crate dir> [--tree <dir>] [--force]"); process.exit(2); }

// lane, JS file (repo relative), trace key (trace-told.mjs), only: the exports the port covers (null: all)
const C = "told-compile", A = "told-answer";
export const MODULES = [
	...["compile-tool", "measure", "told", "span", "answer-parts", "scene-problems", "manual-parts", "hush", "balance", "low-rows", "inside", "edit", "shapes", "placed", "offender", "bodies", "gaps", "walk-told", "reach-why", "held-rows", "load-rows", "palm-rows", "instances", "prompt", "render", "outline", "figure"].map(m => ({ lane: C, js: `src/lowvis/pi/${m}.mjs`, key: `pi/${m}` })),
	{ lane: C, js: "src/lowvis/jumps.js", key: "lowvis/jumps" },
	...["figure", "parts"].map(m => ({ lane: C, js: `src/lowvis/studio/${m}.js`, key: `studio/${m}` })),
	...["scene", "scene-pick", "line-objects", "take", "attach", "install", "contacts", "carried", "gaps", "tops", "first-hit"].map(m => ({ lane: A, js: `src/lowvis/studio/${m}.js`, key: `studio/${m}` })),
	...["motion-fit", "motion-sides", "motion-facts", "motion-props", "motion-request", "motion-left", "motion-since", "motion-leftovers", "motion-kept", "motion-engine", "motion-run", "human-kernel-install", "human-kernel-motion"].map(m => ({ lane: A, js: `bin/agent/${m}.mjs`, key: `agent/${m}` })),
	{ lane: A, js: "bin/agent/motion-door.mjs", key: "agent/motion-door", only: ["answerOf"], note: "only answerOf (the answer of a motion); the tool's plumbing (background jobs, turns, drafts) is the page's and the host's" },
	// the Studio's record functions the kernel arm's install runs (human-kernel-install.mjs studio()): only these exports,
	// and of them only the paths an install reaches
	...[["src/scene-objects.js", "scene_objects", ["createSculptObject", "createSceneObject", "updateSceneObject", "setSceneObjectAttach", "setSceneObjectParent", "removeSceneObject"]], ["src/scenes.js", "scenes", ["createCharacterEntry"]], ["src/scene-form.js", "scene_form", ["lookForForm"]], ["src/object-made.js", "object_made", ["madeArgs"]], ["native/kernel/crates/cc-motion/rigs/index.js", "rigs", ["skeletonFor"]], ["src/motion-v4/track/codec.js", "codec", ["decodeRawTrack"]], ["src/motion-v4/track/literal.js", "literal", ["placedTake"]], ["src/domains/motion/take-source.js", "take_source", ["takeSource", "normalizeTakeSource"]]]
		.map(([js, stem, only]) => ({ lane: A, js, key: `records/${stem}`, only, note: `only ${only.join(", ")}, the paths an install of a motion reaches` })),
];
// not stubbed: exports of a module the port leaves to the host (the model session, the page, the run files)
const LEAVE = {
	"pi/prompt": ["specFormat", "systemPrompt", "sectionsOf"],
	"agent/human-kernel-motion": ["kernelMotionOn", "useKernelMotion", "writerDeps"],
	"studio/figure": ["workerName", "lookClash", "launchValue"],
	"studio/tops": ["drawn"],
};

const snake = n => n.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2").replace(/-/g, "_").toLowerCase();
const KEYWORDS = new Set(["as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "box", "yield", "try", "macro", "final", "override", "priv", "typeof", "unsized", "virtual", "abstract", "become", "do"]);
const rustName = n => { const s = snake(n); return KEYWORDS.has(s) ? `${s}_` : s; };
/** Top-level comma split of a parameter list. */
function split(text) {
	const out = []; let depth = 0, cur = "", quote = null;
	for (const ch of text) {
		if (quote) { cur += ch; if (ch === quote) quote = null; continue; }
		if (ch === '"' || ch === "'" || ch === "`") { quote = ch; cur += ch; continue; }
		if ("([{".includes(ch)) depth++;
		if (")]}".includes(ch)) depth--;
		if (ch === "," && depth === 0) { out.push(cur.trim()); cur = ""; continue; }
		cur += ch;
	}
	if (cur.trim()) out.push(cur.trim());
	return out;
}
const paramName = (p, i) => { const m = /^(?:\.\.\.)?([A-Za-z_$][\w$]*)/.exec(p); return m ? rustName(m[1]) : `arg${i}`; };
/** The text between the parenthesis at `at` and its match. */
function inParens(src, at) { let depth = 0; for (let i = at; i < src.length; i++) { if (src[i] === "(") depth++; if (src[i] === ")" && --depth === 0) return src.slice(at + 1, i); } return ""; }

function exportsOf(src) {
	const fns = [], values = [], reexports = [];
	for (const m of src.matchAll(/^export (async )?function\*? ?([A-Za-z_$][\w$]*)\s*\(/gm)) fns.push({ name: m[2], async: !!m[1], params: split(inParens(src, m.index + m[0].length - 1)) });
	for (const m of src.matchAll(/^export const ([^;\n]*)/gm)) {
		// one or more declarations: name = value, name = value
		for (const d of split(m[1])) {
			const r = /^([A-Za-z_$][\w$]*)\s*=\s*(async\s+)?(?:\(|([A-Za-z_$][\w$]*)\s*=>)/.exec(d);
			if (r) {
				const at = m.index + "export const ".length + m[1].indexOf(d) + r[0].length - (r[3] ? r[3].length + 2 : 1);
				const params = r[3] ? [r[3]] : split(inParens(src, src.indexOf("(", m.index + "export const ".length + m[1].indexOf(d))));
				if (r[3] || /=>/.test(d)) { fns.push({ name: r[1], async: !!r[2], params }); continue; }
				void at;
			}
			const v = /^([A-Za-z_$][\w$]*)\s*=/.exec(d); if (v) values.push(v[1]);
		}
	}
	for (const m of src.matchAll(/^export \{([^}]*)\} from "([^"]+)"/gm)) reexports.push(`${m[1].trim()} (from ${m[2]})`);
	return { fns, values, reexports };
}

const lanes = { [C]: [], [A]: [] }, folders = new Map();
for (const mod of MODULES) {
	const src = readFileSync(join(tree, mod.js), "utf8"), lines = src.split("\n").length - (src.endsWith("\n") ? 1 : 0);
	const [folder, stem] = mod.key.split("/"), file = `src/${folder}/${rustName(stem)}.rs`;
	(folders.get(folder) ?? folders.set(folder, []).get(folder)).push(rustName(stem));
	lanes[mod.lane].push({ ...mod, file, lines });
	const out = join(crate, file);
	if (existsSync(out) && !force) continue;
	const ex = exportsOf(src), leave = new Set(LEAVE[mod.key] ?? []);
	const fns = ex.fns.filter(f => !leave.has(f.name) && (!mod.only || mod.only.includes(f.name))).filter((f, i, a) => a.findIndex(g => g.name === f.name) === i);
	if (mod.only) for (const name of mod.only) if (!fns.some(f => f.name === name)) { const m = new RegExp(`const ${name} = \\(?([^)=]*)\\)? =>`).exec(src); if (m) fns.push({ name, async: false, params: split(m[1]) }); }
	const doc = [
		`//! ${mod.js} (${lines} lines), ported one to one into the crate cc-told (lane ${mod.lane}, native/kernel/PORT-told.md). The JS is`,
		`//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a`,
		`//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:`,
		`//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact ${rustName(folder)}_${rustName(stem)}`,
		`//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.`,
		...(mod.note ? [`//! Covers ${mod.note}.`] : []),
		...(ex.values.length ? [`//! Exported values of the JS (constants and tables the port defines here): ${ex.values.join(", ")}.`] : []),
		...(ex.reexports.length ? [`//! Re-exports of the JS (the port uses the module that declares them): ${ex.reexports.join("; ")}.`] : []),
		...(leave.size ? [`//! Left to the host (not ported, PORT-told.md "Not ported"): ${[...leave].join(", ")}.`] : []),
		...(fns.some(f => f.async) ? [`//! Async in the JS (no trace; checked by the whole oracle): ${fns.filter(f => f.async).map(f => f.name).join(", ")}.`] : []),
	];
	const body = [
		...doc,
		"#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]",
		"use cc_motion::js::JsVal;",
		"use cc_motion::trace::{Adapter, Call};",
		"use cc_motion::types::Res;",
		"",
		...fns.flatMap(f => {
			const params = f.params.map((p, i) => `${paramName(p, i)}: &JsVal`);
			return [`/// \`${f.name}(${f.params.join(", ").replace(/\n\s*/g, " ")})\`${f.async ? " (async in the JS)" : ""}.`, `pub fn ${rustName(f.name)}(${params.join(", ")}) -> Res<JsVal> {`, `\ttodo!("${mod.key}.${f.name}")`, "}", ""];
		}),
		"/// The trace adapters of this module: (exported JS name, run on a sample).",
		"pub fn adapters() -> Vec<(&'static str, Adapter)> {",
		"\tvec![",
		...fns.filter(f => !f.async).flatMap(f => [
			`\t\t("${f.name}", |call: &mut Call| {`,
			...f.params.map((p, i) => `\t\t\tlet ${paramName(p, i)}: JsVal = call.arg(${i});`),
			`\t\t\tlet result_ = ${rustName(f.name)}(${f.params.map((p, i) => `&${paramName(p, i)}`).join(", ")});`,
			"\t\t\tcall.done(result_)",
			"\t\t}),",
		]),
		"\t]",
		"}",
		"",
	];
	mkdirSync(dirname(out), { recursive: true });
	writeFileSync(out, body.join("\n"));
}
for (const [folder, mods] of folders) writeFileSync(join(crate, `src/${folder}/mod.rs`), `//! The told group's modules of ${folder === "pi" ? "src/lowvis/pi" : folder === "studio" ? "src/lowvis/studio" : folder === "agent" ? "bin/agent" : "src/lowvis"} (one file per JS module). Written by tools/oracle/told/stubs.mjs.\n${mods.map(m => `pub mod ${m};`).join("\n")}\n`);
const tests = ["//! One test per told module: its port against its traces (cc_motion::trace). Written by tools/oracle/told/stubs.mjs.",
	"//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact <folder>_<module>",
	"use cc_motion::trace::{check_module, Adapter};", "",
	"fn check(module: &str, adapters: Vec<(&'static str, Adapter)>) {",
	"\t// the told traces sit where cc_motion::trace reads them (CC_MOTION_TRACES), one folder per module key",
	"\tif let Ok(dir) = std::env::var(\"CC_TOLD_TRACES\") {",
	"\t\tstd::env::set_var(\"CC_MOTION_TRACES\", dir);",
	"\t}",
	"\tlet r = check_module(module, adapters).unwrap_or_else(|e| panic!(\"{e}\"));",
	"\tlet ok = r.not_ported.is_empty() && r.no_adapter.is_empty() && r.failures.is_empty();",
	"\tif r.functions == 0 {",
	"\t\tprintln!(\"{module}: no traced function (checked through its callers' traces and the told oracles)\");",
	"\t\treturn;",
	"\t}",
	"\tprintln!(\"{module}: {} traced functions, {} of {} samples pass\", r.functions, r.passed, r.samples);",
	"\tif !ok {",
	"\t\tpanic!(\"{module}: {} of {} samples pass; not ported: [{}]; no adapter: [{}]; failures:\\n{}\", r.passed, r.samples, r.not_ported.join(\", \"), r.no_adapter.join(\", \"), r.failures.join(\"\\n\"));",
	"\t}",
	"}", "",
	...MODULES.flatMap(m => { const [f, s] = m.key.split("/"); return ["#[test]", `fn ${rustName(f)}_${rustName(s)}() {`, `\tcheck("${m.key}", cc_told::${f}::${rustName(s)}::adapters());`, "}", ""]; }),
];
mkdirSync(join(crate, "tests"), { recursive: true });
writeFileSync(join(crate, "tests/traces.rs"), tests.join("\n"));
console.log(JSON.stringify(Object.fromEntries(Object.entries(lanes).map(([l, ms]) => [l, { modules: ms.length, lines: ms.reduce((a, m) => a + m.lines, 0), files: ms.map(m => `${m.js} ${m.lines} -> ${m.file}`) }])), null, 1));
