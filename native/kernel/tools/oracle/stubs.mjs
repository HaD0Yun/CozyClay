#!/usr/bin/env node
// Writes the typed stubs of native/kernel/crates/cc-motion from the module traces (trace-select.mjs) and the engine's
// source: src/state.rs (the engine's working state, every field any traced call reads or writes, typed by the values
// seen) and src/m/<module>.rs (one file per engine module: a stub per exported function, its signature typed from its
// parameter names and the values its traces hold, and the adapter that runs it on a trace sample).
//   node stubs.mjs <traces dir> <crate dir> [--tree <dir>] [--force]
// A module file that exists is left alone (a lane owns it once written) unless --force; state.rs is always written.
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const argv = process.argv.slice(2), flag = n => { const i = argv.indexOf(n); if (i < 0) return false; argv.splice(i, 1); return true; }, opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const force = flag("--force"), tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../..")), [tracesDir, crateDir] = argv;
const engineDir = join(tree, "src/lowvis/engine-simple");

// ---- the kinds of the engine's working state, by the names the JS gives them ----
const PARAM_KIND = { aux: "Aux", def: "Def", spec: "Spec", written: "Spec", c: "Char", B: "Body", U: "Upper", h: "HandU", p: "Prop", props: "Props", k: "Key", st: "Gait", P: "Pose", pose: "Pose", byId: "ById", chars: "Chars", l: "Line", ft: "Foot" };
// a module that gives a name another meaning
const MODULE_KIND = { "prop-keys": { k: "PropKey" }, ride: { k: "PropKey" }, "hand-turn": { st: "Wrist" } };
const kindOf = (m, name) => MODULE_KIND[m]?.[name] ?? PARAM_KIND[name];
const NESTED = { // kind -> field -> [shape, kind]; shape: one | vec | vecnull | map | mapvec
	Char: { body: ["vec", "Body"], keys: ["mapvec", "Key"], pose: ["one", "Pose"], solved: ["one", "Pose"], world: ["one", "Pose"], poseNow: ["one", "Pose"], U: ["one", "Upper"], prevB: ["one", "Body"], bodyNow: ["one", "Body"], feetPrev: ["vec", "Foot"] },
	Body: { feet: ["vec", "Foot"] },
	Prop: { keys: ["vec", "PropKey"], shownKeys: ["vec", "PropKey"] },
	Upper: { hands: ["vec", "HandU"], feet: ["vecnull", "FootU"] },
	Props: { "*": ["one", "Prop"] },
	ById: { "*": ["one", "Char"] },
	Chars: { "*": ["one", "Char"] },
};
const KINDS = ["Char", "Body", "Foot", "Upper", "HandU", "FootU", "Key", "Prop", "PropKey", "Pose", "Gait", "Wrist", "Line"];
const DOC = {
	Char: "A character as engine.js builds it (`c`): its body frames, keys, the pose of the frame before and this one, and what the modules keep on it between frames.",
	Body: "A body frame (`B`, solve.js): the Hips place, the pelvis turn, the heading, the feet and the rest hands, and the marks the body layer puts on it.",
	Foot: "A foot of a body frame (`B.feet[i]`): the ankle place, its turn, planted, the floor under it.",
	Upper: "The upper-body overrides of a frame (`U`, solve.js): the hands, feet, trunk angles, look, and what the solve is told.",
	HandU: "A hand of `U` (`U.hands[i]`): its blend from and to, its weight, and the words that shape it.",
	FootU: "A keyed foot of `U` (`U.feet[i]`, null for a foot the body layer keeps).",
	Key: "A key of a character's layer (`c.keys.<field>[i]`): its frame, target, blend and what the engine works out for it.",
	Prop: "A prop as engine.js keeps it (`props[id]`): its box, its place and turn now, who holds it, its keys.",
	Pose: "A solved pose (`P`, solve.js): pos and quat of the 17 joints and what the solve reports with them.",
	Gait: "The state the body layer walks with (`st`, gait.js and posture.js).",
	Line: "A line (`l`, line.js): its points, speeds and fastenings.",
	PropKey: "A key of a prop's own layer (`p.keys[i]`, prop-keys.js and ride.js): tip, move, launch, ride, hide, show.",
	Wrist: "A hand's wrist state as hand-turn.js keeps it (`st` of nextWrist).",
};

const tags = new Set(["f32", "f64", "u8", "i8", "u16", "i16", "u32", "i32", "u8c"]);
function form(x) {
	if (x === undefined) return "undef";
	if (x === null) return "null";
	if (typeof x === "number") return "num";
	if (typeof x === "boolean") return "bool";
	if (typeof x === "string") return "str";
	if (Array.isArray(x)) {
		if (x.length === 3 && x.every(v => form(v) === "num")) return "v3";
		if (x.length === 4 && x.every(v => form(v) === "num")) return "q4";
		if (x.length && x.every(v => form(v) === "num")) return "nums";
		if (x.length && x.every(v => form(v) === "v3")) return "v3s";
		if (x.length && x.every(v => form(v) === "q4")) return "q4s";
		if (x.length && x.every(v => form(v) === "bool")) return "bools";
		if (x.length && x.every(v => form(v) === "str")) return "strs";
		return x.length ? "arr" : "empty";
	}
	if (x.$ !== undefined) {
		if (["inf", "-inf", "nan", "-0"].includes(x.$)) return "num";
		if (x.$ === "undef") return "undef";
		if (tags.has(x.$)) return x.$;
		return x.$; // map set fn sym ref
	}
	return "obj";
}
const census = Object.fromEntries(KINDS.map(k => [k, new Map()])); // kind -> field -> Set(forms)
const note = (kind, field, f) => { const m = census[kind]; if (!m.has(field)) m.set(field, new Set()); m.get(field).add(f); };
function resolver(tree) { return v => (v && v.$ === "ref" && typeof v.to === "string" ? at(tree, v.to) : v); }
function at(tree, path) { let v = tree; for (const k of path.slice(1).split("/")) { if (v == null || typeof v !== "object") return undefined; v = Array.isArray(v) ? v[Number(k)] : v[k]; } return v; }
function walk(kind, v, res, depth = 0) {
	v = res(v);
	if (!v || typeof v !== "object" || Array.isArray(v) || v.$ !== undefined || depth > 6) return;
	const nest = NESTED[kind] ?? {};
	if (kind === "Props" || kind === "ById" || kind === "Chars") { for (const [k, x] of Object.entries(v)) if (!k.startsWith("@@")) walk(nest["*"][1], x, res, depth + 1); return; }
	if (!census[kind]) return;
	for (const [f, x0] of Object.entries(v)) {
		const x = res(x0), n = nest[f];
		if (n) {
			note(kind, f, `kind:${n[0]}:${n[1]}`);
			if (n[0] === "one") walk(n[1], x, res, depth + 1);
			else if ((n[0] === "vec" || n[0] === "vecnull") && Array.isArray(x)) x.forEach(e => walk(n[1], e, res, depth + 1));
			else if (n[0] === "mapvec" && x && typeof x === "object") Object.values(x).forEach(list => Array.isArray(res(list)) && res(list).forEach(e => walk(n[1], e, res, depth + 1)));
			continue;
		}
		note(kind, f, form(x));
		if (Array.isArray(x)) for (const e of x) { const fe = form(res(e)); if (fe === "obj") note(kind, `${f}[]`, "obj"); }
	}
}

// ---- traces ----
const modules = readdirSync(engineDir).filter(f => f.endsWith(".js")).map(f => f.slice(0, -3)).sort();
const fns = new Map(); // module -> [{ name, params, samples }]
for (const m of modules) {
	const dir = join(tracesDir, m), list = [];
	if (existsSync(dir)) for (const f of readdirSync(dir).filter(f => f.endsWith(".json")).sort()) { const t = JSON.parse(readFileSync(join(dir, f), "utf8")); list.push({ name: t.fn, params: t.params, samples: t.samples, coverage: t.coverage }); }
	fns.set(m, list);
}
const summary = existsSync(join(tracesDir, "summary.json")) ? JSON.parse(readFileSync(join(tracesDir, "summary.json"), "utf8")) : [];
// exported functions with no trace (called only inside their module, or by no corpus pair) still get a stub
for (const r of summary) { const [m, n] = [r.fn.slice(0, r.fn.indexOf(".")), r.fn.slice(r.fn.indexOf(".") + 1)]; const list = fns.get(m) ?? []; if (!list.some(x => x.name === n)) list.push({ name: n, params: r.params ?? [], samples: [], note: r.note }); fns.set(m, list); }

const argForms = new Map(), outForms = new Map(), mutated = new Map();
for (const [m, list] of fns) for (const t of list) {
	const key = `${m}.${t.name}`, af = (t.params ?? []).map(() => new Set()), of = new Set(), mut = new Set();
	for (const s of t.samples) {
		const res = resolver(s.in), args = s.in.args ?? [];
		args.forEach((a, i) => {
			const name = t.params?.[i], kind = kindOf(m, name), v = res(a);
			if (af[i]) af[i].add(form(v));
			if (kind && v && typeof v === "object" && !Array.isArray(v) && v.$ === undefined) walk(kind, v, res);
		});
		of.add(s.threw ? "threw" : s.out === undefined ? "undef" : form(resolver({ args, out: s.out })(s.out)));
		for (const w of s.writes ?? []) { const i = Number(w.path.split("/")[2]); mut.add(i); const name = t.params?.[i], kind = kindOf(m, name); if (kind && census[kind]) { const f = w.path.split("/")[3]; if (f && !(NESTED[kind] ?? {})[f] && w.path.split("/").length === 4) note(kind, f, w.deleted ? "undef" : form(w.value)); } }
	}
	argForms.set(key, af); outForms.set(key, of); mutated.set(key, mut);
}

// ---- Rust types from forms ----
const RUST_KEYWORDS = new Set(["as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen"]);
const NO_RAW = new Set(["self", "Self", "super", "crate"]); // keywords a raw identifier cannot be: a trailing _
const snake = n => { const s = n.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z])([A-Z][a-z])/g, "$1_$2").toLowerCase().replace(/[^a-z0-9_]/g, "_"); const t = /^[0-9]/.test(s) ? `_${s}` : s; return NO_RAW.has(t) ? `${t}_` : RUST_KEYWORDS.has(t) ? `r#${t}` : t; };
const used = new Map(); // field rust names per struct: keep them distinct (B and b both give "b")
function typeOf(forms) {
	const f = new Set([...forms].filter(x => x !== "undef" && x !== "null")), nullable = forms.has("null");
	let t;
	const only = (...xs) => [...f].every(x => xs.includes(x));
	if (!f.size) t = "JsVal";
	else if ([...f].every(x => x.startsWith("kind:"))) { const [, shape, kind] = [...f][0].split(":"); t = shape === "one" ? kind : shape === "vec" ? `Vec<${kind}>` : shape === "vecnull" ? `Vec<Option<${kind}>>` : shape === "mapvec" ? `Obj<Vec<${kind}>>` : "JsVal"; }
	else if (only("num")) t = "f64";
	else if (only("bool")) t = "bool";
	else if (only("str")) t = "String";
	else if (only("v3")) t = "V3";
	else if (only("q4")) t = "Q";
	else if (only("v3", "nums", "q4", "empty")) t = "Vec<f64>";
	else if (only("v3s", "empty")) t = "Vec<V3>";
	else if (only("q4s", "empty")) t = "Vec<Q>";
	else if (only("bools", "empty")) t = "Vec<bool>";
	else if (only("strs", "empty")) t = "Vec<String>";
	else if (only("f32")) t = "Vec<f32>";
	else if (only("u8")) t = "Vec<u8>";
	else t = "JsVal";
	if (t === "JsVal") return "JsVal"; // JsVal holds null and undefined itself
	return nullable ? `Option<${t}>` : t; // null: None (a field absent too, see the struct's doc)
}

// ---- state.rs ----
const out = [];
out.push(`//! The engine's working state: the objects engine.js and its modules pass among themselves and add fields to as they
//! go. Written by native/kernel/tools/oracle/stubs.mjs from the module traces: every field that a traced call of any
//! module read or wrote, typed by the values seen (JsVal where they differ in kind). Every field is an Option: None is
//! a field the JS object does not have (or has as undefined); a field seen holding null is Option<T> too, null being
//! None, and keeps the JS's own null where that differs (JsVal). A field a port finds missing goes into \`more\` and
//! is named to the join, which adds it here (no lane changes this file).
//! A field the traces never saw read or written is not listed; the JS sets some fields only on frames the traces did
//! not sample.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::{Q, V3};
use crate::types::Obj;
`);
const conv = [];
for (const kind of KINDS) {
	const fields = [...census[kind]].filter(([f]) => !f.endsWith("[]")).sort((a, b) => (a[0] < b[0] ? -1 : 1));
	const names = new Set();
	out.push(`/// ${DOC[kind]}\n#[derive(Clone, Debug, Default, PartialEq)]\npub struct ${kind} {`);
	const rows = [];
	for (const [f, forms] of fields) {
		let r = snake(f); while (names.has(r)) r = `${r}_`; names.add(r);
		const t = typeOf(forms), seen = [...forms].map(x => x.replace(/^kind:[a-z]+:/, "")).sort().join(" ");
		rows.push({ f, r, t });
		out.push(`\t/// \`${f}\` (seen: ${seen})\n\tpub ${r}: Option<${t}>,`);
	}
	out.push(`\t/// Fields not listed above, as the JS holds them.\n\tpub more: Vec<(String, JsVal)>,\n}\n`);
	conv.push({ kind, rows });
}
out.push(`// ---- trace conversions (js.rs FromJs / ToJs): a JS object of the traces to the struct and back ----
use crate::js::{FromJs, ToJs};
`);
for (const { kind, rows } of conv) {
	out.push(`impl FromJs for ${kind} {
	fn from_js(v: &JsVal) -> Self {
		let mut s = ${kind}::default();
		if let JsVal::Obj(fields) = v {
			for (k, x) in fields {
				match k.as_str() {
${rows.map(r => `\t\t\t\t\t${JSON.stringify(r.f)} => s.${r.r} = if *x == JsVal::Undef { None } else { Some(FromJs::from_js(x)) },`).join("\n")}
					_ => s.more.push((k.clone(), x.clone())),
				}
			}
		}
		s
	}
}
impl ToJs for ${kind} {
	fn to_js(&self) -> JsVal {
		#[allow(unused_mut)]
		let mut f: Vec<(String, JsVal)> = Vec::new();
${rows.map(r => `\t\tif let Some(x) = &self.${r.r} {\n\t\t\tf.push((${JSON.stringify(r.f)}.into(), x.to_js()));\n\t\t}`).join("\n")}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}
`);
}
mkdirSync(join(crateDir, "src/m"), { recursive: true });
writeFileSync(join(crateDir, "src/state.rs"), out.join("\n"));

// ---- module stubs ----
const KIND_TYPE = { Aux: "Aux", Def: "Def", Spec: "Spec", PropKey: "PropKey", Wrist: "Wrist", Char: "Char", Body: "Body", Upper: "Upper", HandU: "HandU", Prop: "Prop", Props: "Obj<Prop>", Key: "Key", Gait: "Gait", Pose: "Pose", ById: "Obj<Char>", Chars: "Vec<Char>", Line: "Line", Foot: "Foot" };
function paramType(m, name, forms, mut) {
	const kind = kindOf(m, name), f = new Set([...forms].filter(x => x !== "undef"));
	if (kind && [...f].every(x => x === "obj" || x === "null")) return { t: KIND_TYPE[kind], by: mut ? "&mut " : "&", conv: KIND_TYPE[kind] };
	if (f.size === 1 && f.has("fn")) return { t: "Callback", by: "&mut ", conv: "fn" };
	const t = typeOf(forms.size ? forms : new Set(["obj"]));
	const big = !["f64", "bool", "V3", "Q", "Option<f64>", "Option<bool>", "Option<V3>", "Option<Q>"].includes(t);
	return { t, by: mut ? "&mut " : big ? "&" : "", conv: t };
}
// hand-written signatures: the whole build (the oracle's entry; no trace: the whole-engine oracle checks it)
const SPECIAL = {
	"engine.buildClip": `/// \`buildClip(written, def)\`: the whole build, { clip, aux } (carry.js carriedBuild, hand-hold.js planHolds and
/// line-memo.js keepSteps around buildOnce, as the JS nests them). The balance assist is on when the environment has
/// LOWVIS_BALANCE_ASSIST=1, as balance.js reads it. Checked by the whole-engine oracle (PORT-MOTION.md), not by traces.
pub fn build_clip(written: &Spec, def: &Def) -> Res<Built> {
	todo!("engine.buildClip")
}
`,
};
const retType = forms => { const f = new Set([...forms].filter(x => x !== "threw")); if (!f.size || (f.size === 1 && f.has("undef"))) return "()"; return typeOf(f); };
const lanesOf = {}; // filled by PORT-MOTION.md's table; the stub only names the module
// the modules' exported values (not functions): written as constants of the JS's own value at load
const { pathToFileURL } = await import("node:url");
const numRs = x => (Number.isNaN(x) ? "f64::NAN" : x === Infinity ? "f64::INFINITY" : x === -Infinity ? "f64::NEG_INFINITY" : Number.isInteger(x) && Math.abs(x) < 1e15 ? `${x}.0` : String(x));
function constRs(name, v) {
	const isNums = a => Array.isArray(a) && a.every(x => typeof x === "number");
	if (typeof v === "number") return `pub const ${name}: f64 = ${numRs(v)};`;
	if (isNums(v)) return `pub const ${name}: ${v.length === 3 ? "V3" : v.length === 4 ? "Q" : `[f64; ${v.length}]`} = [${v.map(numRs).join(", ")}];`;
	if (Array.isArray(v) && v.length && v.every(a => isNums(a) && a.length === v[0].length)) return `pub const ${name}: [[f64; ${v[0].length}]; ${v.length}] = [${v.map(a => `[${a.map(numRs).join(", ")}]`).join(", ")}];`;
	if (Array.isArray(v) && v.every(x => typeof x === "string")) return `pub const ${name}: [&str; ${v.length}] = [${v.map(x => JSON.stringify(x)).join(", ")}];`;
	if (v instanceof Set && [...v].every(x => typeof x === "string")) return `/// A Set in the JS (membership is what it is read for).\npub const ${name}: [&str; ${v.size}] = [${[...v].map(x => JSON.stringify(x)).join(", ")}];`;
	if (typeof v === "symbol") return `// ${name}: a symbol (the key the JS keeps a scene's lines under in props); the port keeps lines in its own field.`;
	let json; try { json = JSON.stringify(v, (k, x) => { if (typeof x === "function") throw new Error("fn"); return x; }); } catch { return `// ${name}: an object of functions (see its uses).`; }
	return `/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.\npub const ${name}_JSON: &str = r#"${json}"#;`;
}
let wrote = 0;
const KEEP = new Set(["math"]); // ported with the shared math (src/math.rs): never written over
for (const m of modules) {
	const file = join(crateDir, "src/m", `${snake(m).replace(/^r#/, "")}.rs`);
	if (existsSync(file) && (!force || KEEP.has(m))) continue;
	const list = (fns.get(m) ?? []).sort((a, b) => (a.name < b.name ? -1 : 1)), src = readFileSync(join(engineDir, `${m}.js`), "utf8"), lines = src.split("\n").length;
	const body = [`//! engine-simple/${m}.js (${lines} lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by \`cargo test -p cc-motion ${snake(m).replace(/^r#/, "")}\` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
`];
	const ns = await import(pathToFileURL(join(engineDir, `${m}.js`)).href), declared = n => new RegExp(`(^|\\n)export const [^\\n]*\\b${n} = |(^|\\n)export const ${n}\\b`).test(src);
	const consts = Object.entries(ns).filter(([n, v]) => typeof v !== "function" && declared(n));
	if (consts.length) body.push(`// ---- the module's exported values, as the JS has them at load ----\n${consts.map(([n, v]) => constRs(n, v)).join("\n")}\n`);
	const adapters = [];
	for (const t of list) {
		const key = `${m}.${t.name}`, params = t.params ?? [], af = argForms.get(key) ?? [], mut = mutated.get(key) ?? new Set();
		// a destructured parameter ({ a, b = 1 }) is one argument, an object of words: named opts<i>
		const sig = params.map((p, i) => p.startsWith("{") || p.startsWith("[") ? { name: `opts${i}`, js: p, ...paramType(m, "", af[i] ?? new Set(), mut.has(i)) } : p.startsWith("...") ? { name: snake(p.slice(3)).replace(/^r#/, ""), js: p, t: "Vec<JsVal>", by: "&", conv: "Vec<JsVal>" } : { name: ((b) => (RUST_KEYWORDS.has(b) ? `${b}_` : b))(snake(p).replace(/^r#/, "")), js: p, ...paramType(m, p, af[i] ?? new Set(), mut.has(i)) });
		// distinct Rust names
		const seen = new Set(); for (const s of sig) { while (seen.has(s.name)) s.name += "_"; seen.add(s.name); }
		if (SPECIAL[key]) { body.push(SPECIAL[key]); continue; }
		const ret = retType(outForms.get(key) ?? new Set()), fname = ((b) => (RUST_KEYWORDS.has(b) ? `${b}_` : b))(snake(t.name).replace(/^r#/, ""));
		const cov = t.coverage ? ` Traces: ${t.samples.length} calls reaching ${t.coverage.traced} of the ${t.coverage.corpus} blocks the corpus reaches (${t.coverage.blocks} in all).` : t.note ? ` ${t.note}.` : " No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.";
		body.push(`/// \`${t.name}(${(t.params ?? []).join(", ")})\`.${cov}\npub fn ${fname}(${sig.map(s => `${s.name}: ${s.by}${s.t}`).join(", ")}) -> Res<${ret}> {\n\t// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body\n\tcrate::trace::answer("${m}.${t.name}").unwrap_or_else(|| todo!("${m}.${t.name}"))\n}\n`);
		if (!t.samples.length) continue;
		const lets = sig.map((s, i) => s.conv === "fn" ? `\tlet mut ${s.name} = call.callback(${i});` : `\tlet mut ${s.name}: ${s.t} = call.arg(${i});`);
		const pass = sig.map(s => (s.conv === "fn" ? `&mut ${s.name}` : `${s.by}${s.name}`)).join(", ");
		const back = sig.map((s, i) => (s.by === "&mut " && s.conv !== "fn" ? `\tcall.put(${i}, &${s.name});` : null)).filter(Boolean);
		adapters.push(`\t(${JSON.stringify(t.name)}, |call: &mut Call| {\n${lets.join("\n")}\n\tlet result_ = ${fname}(${pass});\n${back.join("\n")}${back.length ? "\n" : ""}\tcall.done(result_)\n\t}),`);
	}
	body.push(`/// The trace adapters of this module: (exported JS name, run on a sample).\npub fn adapters() -> Vec<(&'static str, Adapter)> {\n\tvec![\n${adapters.join("\n")}\n\t]\n}\n`);
	writeFileSync(file, body.join("\n")); wrote++;
}
// m/mod.rs and tests/traces.rs: every module, one test each
const rs = m => snake(m).replace(/^r#/, "");
writeFileSync(join(crateDir, "src/m/mod.rs"), `//! One file per engine-simple module (written by tools/oracle/stubs.mjs; each is its lane's, see PORT-MOTION.md).\n${modules.map(m => `pub mod ${rs(m)};`).join("\n")}\n`);
mkdirSync(join(crateDir, "tests"), { recursive: true });
writeFileSync(join(crateDir, "tests/traces.rs"), `//! One test per engine module: its port against its traces (src/trace.rs). Written by tools/oracle/stubs.mjs.
//!   CC_MOTION_TRACES=<traces dir> cargo test -p cc-motion --test traces -- --exact <module>
use cc_motion::m;
use cc_motion::trace::{check_module, Adapter};

fn check(module: &str, adapters: Vec<(&'static str, Adapter)>) {
	let r = check_module(module, adapters).unwrap_or_else(|e| panic!("{e}"));
	let ok = r.not_ported.is_empty() && r.no_adapter.is_empty() && r.failures.is_empty();
	if r.functions == 0 {
		println!("{module}: no traced function (its values and functions are checked through its callers' traces, engine.js by the whole-engine oracle)");
		return;
	}
	println!("{module}: {} traced functions, {} of {} samples pass", r.functions, r.passed, r.samples);
	if !ok {
		panic!("{module}: {} of {} samples pass; not ported: [{}]; no adapter: [{}]; failures:\\n{}", r.passed, r.samples, r.not_ported.join(", "), r.no_adapter.join(", "), r.failures.join("\\n"));
	}
}
${modules.map(m => `
#[test]
fn ${rs(m)}() {
	check(${JSON.stringify(m)}, m::${rs(m)}::adapters());
}`).join("\n")}
`);
console.log(JSON.stringify({ state: Object.fromEntries(KINDS.map(k => [k, census[k].size])), modules: modules.length, wrote }));
