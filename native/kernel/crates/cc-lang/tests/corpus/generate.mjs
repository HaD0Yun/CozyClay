// The equality corpus of the scene language: scripts made by rule (every construct alone and combined, values at both
// ends, a deliberate error on each kind of line), each run through the JavaScript language (bin/agent/box-script.mjs
// runScript) in Node. The Rust language (crates/cc-lang) runs the same scripts in tests/corpus.rs and must give the
// same declarations, or the same error line and text.
//   node native/kernel/crates/cc-lang/tests/corpus/generate.mjs      (from the repository root)
// Writes corpus.json beside this file. A fixed seed: a second run writes the same bytes.
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { runScript } = await import("../../../../../../bin/agent/box-script.mjs");

// ---------- a seeded random source ----------
let seed = 20261208;
const rnd = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const pick = list => list[Math.floor(rnd() * list.length)];
const num = (lo, hi, places = 2) => Number((lo + rnd() * (hi - lo)).toFixed(places));

// ---------- what a run gives, in the form the Rust test compares ----------
const r9 = v => (typeof v === "number" && Number.isFinite(v) ? Math.round(v * 1e9) / 1e9 : v);
function enc(v) {
	if (v === undefined) return { kind: "undefined" };
	if (typeof v === "function") return { kind: "math", name: v.name };
	if (typeof v === "number" && !Number.isFinite(v)) return { kind: "number", text: String(v) };
	if (Array.isArray(v)) return v.map(enc);
	return v;
}
const rounded = v => JSON.parse(JSON.stringify(v, (k, x) => r9(x)));
function outcome(source, state) {
	try {
		const r = runScript(source, state);
		return {
			state: { vars: r.vars, macros: r.macros, decls: r.decls },
			out: rounded({ ok: true, decls: [...r.decls].map(([name, d]) => ({ name, source: d.source, value: d.value })), lines: r.touched.filter(n => r.decls.has(n)).map(n => [n, r.decls.get(n).line]), vars: [...r.vars].map(([name, v]) => ({ name, value: enc(v) })), macros: [...r.macros.keys()], touched: r.touched, deletes: r.deletes, queries: r.queries }),
		};
	} catch (error) {
		if (error?.constructor?.name === "ScriptError") return { state: null, out: { ok: false, line: error.line, message: error.message } };
		return { state: null, out: { ok: false, crash: String(error?.message ?? error) } };
	}
}

const cases = [];
const add = (name, script, before = null) => cases.push({ name, before, script });

// ---------- every construct alone ----------
const colors = ["red", "blue", "Gray", "light_blue", "dark-wood", "wood", "\"#A0b0C0\"", "\"#abc\"", "\"#ab\"", "\"teal\"", "tan", "\"cream \"", "5", "None", "pink", "navy", "\"Off White\"", "beige", "orange", "grey"];
for (const c of colors) add(`color ${c}`, `a = box(1, 1, 1, color=${c})`);
for (const c of colors.slice(0, 8)) add(`colour ${c}`, `a = box(1, 1, 1, colour=${c})\nb = a | color(${c})\nc = color(a, ${c})`);
const boxForms = [
	"box(1, 2, 3)", "box(w=1, h=2, d=3)", "box(size=(1, 2, 3))", "box(size=[1, 2, 3], at=(1, 2))", "box(1, 2, 3, (4, 5))", "box(1, 2, 3, at=(4, 1, 5))",
	"box(0.001, 0.001, 0.001)", "box(60, 30, 60)", "box(60.0001, 1, 1)", "box(1, 30.5, 1)", "box(0, 1, 1)", "box(-1, 1, 1)", "box(1, 1)", "box(1, 1, 1, turn=45)",
	"box(1, 1, 1, turn=-720.5)", "box(1, 1, 1, turn=\"a\")", "box(1, 1, 1, spin=3)", "box(size=(1, 2))", "box(size=0, w=1, h=1, d=1)", "box(1, 1, 1, at=None)",
	"box(1, 1, 1, at=(1, 2, 3, 4))", "box(\"1\", 1, 1)", "box(1e2, 1, 1)", "box(.5, 2., 1e-1)", "box(1, 1, 1, at=[0, 0])", "box(w=2, 1, 1)", "box(1, 1, 1, color=red, colour=blue)",
];
boxForms.forEach((f, i) => add(`box ${i}`, `a = ${f}`));
const thingOps = [
	"a | at(1, 2)", "a | at((1, 2))", "a | at(1, 2, 3)", "at(a, (3, 4))", "a | at()", "a | at(b)", "a | move(1, 2)", "a | move(1, 2, 3)", "a | move((1, 2))", "a | move(1)",
	"a | turn(90)", "a | turn(-450)", "turn(a, 30) | turn(30)", "a | turn()", "a | on(b)", "a | on(b, gap=0.1)", "a | on(b, at=(1, 1))", "on(a, [b, b | move(2, 0)])", "a | on(5)",
	"a | on(b, lift=1)", "a | color(red)", "a | color()", "group(a, b)", "group([a, b])", "group(a, [b, a | move(0, 3)])", "group(a, b, at=(5, 5))", "group(a, b, turn=45)", "group(a, b, at=b)",
	"group()", "group(a, 3)", "group(a, b, scale=2)", "[a, b]", "[a, b | turn(20)] | at(1, 1)", "a | at(1, 2) | turn(15) | move(0.5, 0)", "a | on(b) | on(b)", "move(a, 1, 0, 0)",
];
thingOps.forEach((f, i) => add(`thing op ${i}`, `a = box(0.5, 0.4, 0.3, at=(1, -2), turn=10)\nb = box(1.2, 0.8, 0.6, color=wood) | turn(-30)\nc = ${f}`));
const attrs = ["x", "y", "z", "top", "bottom", "w", "h", "d", "minx", "maxx", "minz", "maxz", "turn", "spot", "size", "spot.x", "spot.z", "spot.y"];
attrs.forEach(a => add(`thing .${a}`, `a = group(box(1, 1, 1), box(0.5, 2, 0.5, at=(1, 0, 1))) | turn(30) | at(2, 3)\nv = a.${a}`));
const personForms = [
	"person(at=(1, 2))", "person(stand, at=(1, 2))", "person(sit, at=(1, 2))", "person(lie, at=(1, 2))", "person(\"sit\", at=(1, 2))", "person(sitting, at=(1, 2))", "person((1, 2))",
	"person((1, 2), sit)", "person(at=(1, 2), posture=lie)", "person(at=(1, 2), posture=None)", "person()", "person(at=(1, 2), face=90)", "person(at=(1, 2), face=\"x\")",
	"person(at=(1, 2), scale=0.2)", "person(at=(1, 2), scale=3)", "person(at=(1, 2), scale=0.19)", "person(at=(1, 2), scale=3.01)", "person(at=(1, 2), color=red)", "person(at=(1, 2), colour=\"#123456\")",
	"person(at=(1, 2), hat=1)", "person(at=t)", "person(at=(1, 2, 3))", "person(at=1)", "person(STAND, at=(0, 0))", "person(Lie, at=(0, 0))", "person(at=(0, 0)) | at(3, 3)", "person(at=(0, 0)) | move(1, 1)",
	"person(at=(0, 0)) | turn(45)", "person(at=(0, 0)) | color(blue)", "person(at=(0, 0)) | color(None)", "person(at=(0, 0), face=10) | turn(-370)", "person(None)", "person(at=(0, 0)) | on(t)",
];
personForms.forEach((f, i) => add(`person ${i}`, `t = box(1, 0.45, 1, at=(3, 3))\np = ${f}\nv = p.x + p.z\nw = p.spot\ne = p.end`));
const pinForms = [
	"pin(30, (1, 1))", "pin(30, at=(1, 1))", "pin(frame=30, at=(1, 1))", "pin(30)", "pin(30, (1, 1), sit)", "pin(30, t, sit, face=90)", "pin(30, t, \"lie\")", "pin(30, (1, 1), y=0.5)",
	"pin(30.4, (1, 1))", "pin(30.5, (1, 1))", "pin(-1, (1, 1))", "pin(0)", "pin(0, (2, 2))", "pin(0, (2, 2), sit, face=180)", "pin(-0.4, (2, 2))", "pin(30, (1, 1)) | pin(20, (2, 2))",
	"pin(30, (1, 1)) | pin(30, (2, 2))", "pin(30, (1, 1)) | pin(0, (2, 2))", "pin(30, (1, 1)) | pin(60)", "pin(30, (1, 1)) | pin(60, (2, 2)) | pin(90, (3, 3), stand)", "pin((1, 1))", "pin(\"x\")",
	"pin(30, (1, 1), walk)", "pin(30, (1, 1), face=\"x\")", "pin(30, (1, 1), y=\"x\")", "pin(30, (1, 1), speed=2)", "pin(30, 40)", "pin(30, q)", "pin(30, q, sit)", "pin(1e9, (1, 1))",
	"pin(30, posture=sit)", "pin(30, (1, 1), sit, stand)",
];
pinForms.forEach((f, i) => add(`pin ${i}`, `t = box(1, 0.45, 1, at=(3, 3))\nq = person(sit, at=(5, 5))\np = person(stand, at=(0, 0), face=30) | ${f}`));
add("pin on a thing", "t = box(1, 1, 1)\np = t | pin(10)");
add("pin with stand word as a thing name", "stand = box(0.4, 0.6, 0.4, at=(1, 1))\np = person(stand, at=(0, 0)) | pin(30, stand, sit)\nq = person(at=stand)");
const sizes = ["wide", "ws", "medium_wide", "\"medium-wide shot\"", "mws", "medium", "ms", "medium_close", "mcu", "close_up", "close", "cu", "extreme_close_up", "ecu", "extreme_wide", "ews", "ls", "long", "full", "establishing", "huge", "\"Wide Shot\"", "5", "None"];
sizes.forEach(z => add(`shot size ${z}`, `p = person(at=(0, 0))\ns = shot(0, 48, size=${z})`));
const views = ["front", "front_three_quarter", "profile", "rear_three_quarter", "back", "side", "threequarter", "frontquarter", "rear", "over", "top", "\"Profile\""];
views.forEach(v => add(`shot view ${v}`, `p = person(at=(0, 0))\ns = shot(0, 48, size=wide, view=${v})`));
const levels = ["ground", "low", "hip", "eye", "high", "overhead", "\"EYE\"", "middle"];
levels.forEach(v => add(`shot level ${v}`, `p = person(at=(0, 0))\ns = shot(0, 48, size=cu, level=${v})`));
const shotForms = [
	"shot(0, 48, size=wide, side=left)", "shot(0, 48, size=wide, side=right)", "shot(0, 48, size=wide, side=up)", "shot(0, 48, size=wide, lens=50)", "shot(0, 48, size=wide, lens=\"x\")",
	"shot(0, 48, size=wide, over=shot)", "shot(0, 48, size=wide, over=travel)", "shot(0, 48, size=wide, over=time)", "shot(0, 48, eye=(0, 1.6, 5), look=(0, 1, 0))", "shot(0, 48, eye=(0, 1.6, 5), look=(0, 1, 0), lens=24)",
	"shot(0, 48, eye=(0, 1.6, 5))", "shot(0, 48, look=(0, 1, 0))", "shot(0, 48, eye=(0, 1.6), look=(0, 1, 0))", "shot(0, 48)", "shot(48, 0, size=wide)", "shot(10, 10, size=wide)", "shot(-1, 10, size=wide)",
	"shot(start=5, end=50, size=wide)", "shot(0.4, 47.6, size=wide)", "shot(0, 48, size=wide, subjects=p)", "shot(0, 48, size=wide, subjects=[p, q])", "shot(0, 48, size=wide, subjects=[t])",
	"shot(0, 48, size=wide, subjects=[p, t])", "shot(0, 48, size=wide, subjects=[nobody])", "shot(0, 48, size=wide, subjects=\"p\")", "shot(0, 48, size=wide, subjects=[5])", "shot(0, 48, size=wide, subjects=None)",
	"shot(0, 48, size=wide, zoom=2)", "shot(0, 48, size=wide, eye=None, look=None)", "shot(\"0\", 48, size=wide)", "shot(0, 48, size=wide, view=profile, level=high, side=right, lens=85, subjects=[q, p])",
	"shot(0, 1e6, size=wide)", "shot(0, 48, eye=(1, 2, 3), look=(1, 2, 3))", "shot(0, 48, size=wide, over=shot, eye=(0, 1, 5), look=(0, 1, 0))",
];
shotForms.forEach((f, i) => add(`shot ${i}`, `t = box(1, 1, 1, at=(2, 2))\np = person(at=(0, 0))\nq = person(sit, at=(1, 1))\ns = ${f}\nv = [s.start, s.end]`));
add("shot of a shot", "p = person(at=(0, 0))\na = shot(0, 10, size=wide)\nb = shot(10, 20, size=wide, subjects=[a])");
add("shot with no person declared", "s = shot(0, 48, size=wide)");
const keyForms = [
	"key(24, eye=(1, 1.5, 4))", "key(24, look=(1, 1, 0))", "key(24, lens=50)", "key(frame=24, eye=(1, 1.5, 4))", "key(24)", "key(0, eye=(1, 1, 1))", "key(48, eye=(1, 1, 1))", "key(47, eye=(1, 1, 1))",
	"key(1, eye=(1, 1, 1))", "key(30) | key(20)", "key(30, lens=24) | key(20, eye=(2, 2, 2)) | key(40)", "key(24, eye=(1, 1))", "key(24, tilt=3)", "key(\"x\")", "key(24.6, lens=35)", "key(24, eye=(1, 1, 1)) | key(24, lens=70)",
];
keyForms.forEach((f, i) => add(`key ${i}`, `p = person(at=(0, 0))\ns = shot(0, 48, eye=(0, 1.6, 5), look=(0, 1, 0), lens=35) | ${f}`));
add("key on a framed shot", "p = person(at=(0, 0))\ns = shot(0, 48, size=wide) | key(10)");
add("key on a thing", "a = box(1, 1, 1)\nb = a | key(10)");
const delForms = ["del(a)", "del(a, b)", "del(\"a\")", "del(zzz)", "del(5)", "del(a); del(a)", "del(a)\na = box(2, 2, 2)", "a = box(3, 3, 3)\ndel(a)", "del(b | move(1, 0))", "x = del(a)"];
delForms.forEach((f, i) => add(`del ${i}`, `a = box(1, 1, 1)\nb = box(1, 1, 1, at=(3, 0))\n${f}`));
const queryForms = ["facts(a)", "facts(a, p)", "facts(\"zz\")", "facts(5)", "gap(a, b)", "gap(a, a)", "gap(a)", "gap()", "gap(a, b | move(10, 0))", "g = gap(a, b)", "gap(a, p)", "gap([a, b], b)", "gap(a, b, b)", "x = facts(a)"];
queryForms.forEach((f, i) => add(`query ${i}`, `a = box(1, 1, 1)\nb = box(1, 1, 1, at=(3, 0, 1))\np = person(at=(5, 5))\n${f}`));
const exprs = [
	"1 + 2 * 3", "(1 + 2) * 3", "2 ** 3 ** 2", "-2 ** 2", "7 % 3", "-7 % 3", "7 % -3", "5 / 0", "5 % 0", "1 / 3", "0.1 + 0.2", "1e400", "-1e400 + 1", "10 - - 2", "+ 4", "--3",
	"1 < 2", "2 <= 2", "3 > 4", "4 >= 5", "1 == 1", "1 != 1", "\"a\" == \"a\"", "[1, 2] == [1, 2]", "a == a", "sin == cos", "zz == zz", "None == None", "True + true", "False", "null", "None + 1",
	"[1, 2] + [3, 4]", "[1, 2] + [3]", "[1, 2] - [3, 4]", "[1, 2] - [3]", "[1, 2] * 2", "[1, 2] / 2", "2 * [1, 2]", "[1, \"a\"] * 2", "[a] + [a]", "\"a\" + \"b\"", "\"a\" * 2", "-[1]", "+[1]", "-\"a\"",
	"sin(30)", "cos(60)", "tan(45)", "atan2(1, 1)", "sqrt(2)", "sqrt(-1)", "abs(-3)", "floor(-2.5)", "ceil(2.1)", "round(2.5)", "round(-2.5)", "pi", "pi(2)", "sin()", "atan2(1)", "sin(\"a\")", "sin(1, 2)",
	"min(3, 1, 2)", "max([3, 1, 2])", "min()", "max([])", "min(1, \"a\")", "len([1, 2, 3])", "len(5)", "len()", "range(5)", "range(2, 5)", "range(0, 1, 0.25)", "range(5, 0, -2)", "range(0, 10, 0)", "range(3000)", "range()",
	"range(1, 2, 3, 4)", "range(\"a\")", "[1, 2, 3][1]", "[1, 2, 3][-1]", "[1, 2, 3][3]", "[1, 2, 3][1.6]", "5[0]", "[1, 2][\"a\"]", "(1, 2)", "()", "[]", "(1,)", "[1, 2,]", "[[1, 2], [3]][0][1]",
	"[i * 2 for i in range(4)]", "[i for i in range(10) if i % 2 == 0]", "[(i, j) for i in range(2) for j in range(3)]", "[i for i in 5]", "[a for a, b in [[1, 2], [3, 4]]]", "[b for a, b in [[1, 2], [3]]]",
	"[x for x, y in [\"ab\", \"cd\"]]", "[y for x, y in [5, 6]]", "[i for i in range(3) if i]", "[[i, j] for i in range(3) for j in range(i)]", "[i for i in range(50) for j in range(50)]",
	"[1, 2].x", "[1, 2].z", "[1, 2].y", "[1, 2, 3].y", "[1, 2, 3, 4].z", "5.x", "a.top", "a.foo", "\"abc\"", "'single'", "\"esc\\\"aped\"", "\"tab\\tx\"", "zz", "zz(1)", "5(1)", "\"a\"(1)", "a(1)",
	"box", "box == box", "[box(1, 1, 1), 5]", "range(0, 1, 0.1)", "0.1 * 3", "1e21", "1e-7", "123456789012345680000", "2 ** 0.5", "(-8) ** (1 / 3)", "10 ** -2", "[1, None] == [1, None]", "[zz] == [zz]",
];
exprs.forEach((e, i) => add(`expr ${i}`, `a = box(1, 1, 1)\nv = ${e}`));
const defs = [
	["def f(x) = x * 2", "v = f(3)"], ["def f(x, y=2) = x + y", "v = [f(1), f(1, 5), f(x=1), f(y=1, x=3)]"], ["def f(x): x + 1", "v = f(1)"], ["def f(x) = x", "v = f()"],
	["def f(n) = f(n + 1)", "v = f(0)"], ["def f(n) = n if 1 else 2", "v = f(1)"], ["def box(x) = x", "v = 1"], ["def f(x, 3) = x", "v = 1"], ["def f(x) = g(x)\ndef g(y) = y + 1", "v = f(1)"],
	["def seat(x, z, f=0) = group(box(0.45, 0.45, 0.45), box(0.45, 0.5, 0.06, at=(0, 0.45, -0.2))) | at(x, z) | turn(f)", "a = seat(1, 2)\nb = seat(3, 4, 90)"], ["def f(a) = a.x", "t = box(1, 1, 1, at=(2, 3))\nv = f(t)"],
	["def f(x) = y", "y = 5\nv = f(1)"], ["def f(x) = x + q", "v = [f(1) for q in range(2)]"], ["def f() = 7", "v = f()"], ["def f(x=zz) = x", "v = f()"], ["def sin(x) = x", "v = sin(30)"], ["def stand(x) = x", "p = person(stand, at=(0, 0))"],
	["def f(x) = x", "v = 1 | f"], ["def f(x, y) = x - y", "v = 5 | f(2)"], ["def f(x) = x", "f = 3\nv = f"], ["def f(x) = x", "v = f"], ["def f(x) = x\ndef f(x) = x * 3", "v = f(2)"], ["def f(x) = x", "v = f(1, 2, 3)"],
	["def f(p) = p | pin(30, (1, 1))", "a = person(at=(0, 0)) | f"], ["def f(s) = s", "p = person(at=(0, 0))\ns = shot(0, 10, size=wide) | f"],
];
defs.forEach(([d, use], i) => add(`def ${i}`, `${d}\n${use}`));
const syntax = [
	"a = box(1, 1, 1) # a comment", "a = box(1, 1, 1); b = box(2, 2, 2)", "a = box(\n  1,\n  1,\n  1\n)", "a = box(1, 1, 1)\n  | at(1, 1)\n  | turn(30)", "a = box(1, 1, 1) \\\n | at(2, 2)",
	"a = box(1, 1, 1) |\n at(2, 2)", "a = [\n box(1, 1, 1),\n box(1, 1, 1, at=(2, 0))\n]", "a = box(1, 1, 1)\n\n\nb = box(1, 1, 1)", "a = (1", "a = [1, 2", "a = box(1, 1, 1))", "a = 1 2", "a = @", "a = \"open",
	"a = \"line\nbreak\"", "a = 1 = 2", "a == 1", "= 5", "def = 3", "def (x) = 1", "1 + ", "a = box(1, 1, 1).", "a = box(1, 1, 1).5", "a = [x for 5 in range(3)]", "a = [x for x range(3)]", "a = [x for x in range(3)",
	"a = box(1, 1, 1, at=)", "a = box(1, 1, 1,, 1)", "a = {1}", "a = 1 ! 2", "a = 1 !", "a = 1 : 2", "a = 1 < 2 < 3", "x = 1; ; y = 2", "a = 'it''s'", "a = \"a\\\\b\"", "a = 1e", "a = 1.5.5", "a = .5 + 5.",
	"a = \u540d\u524d", "\u540d\u524d = box(1, 1, 1)", "a = _x", "_x = 2", "a = x1y2", "a = \ud83d\ude00", "a = '\ud83d\ude00'", "a = box(1, 1, 1)\r\nb = box(2, 2, 2)", "\ta = 1", "a = \\", "a = [x for x, in range(3)]", "a = (1, 2", "a = f(x=1, x=2)",
	"a = box(1, 1, 1)\n|", "| at(1, 1)", "a = box(1, 1, 1)\n# c\n  | at(1, 1)", "a = box(1, 1, 1)\n\"|\"", "a = 1 ** ", "a = [i for i in range(3) if]", "a = box(1, 1, 1) | ", "a = box(1, 1, 1) | 5",
];
syntax.forEach((s, i) => add(`syntax ${i}`, s));
const names = [
	"a = box(1, 1, 1)\na = person(at=(0, 0))", "a = box(1, 1, 1)\na = 5", "a = 5\na = box(1, 1, 1)\nv = a.x", "box = box(1, 1, 1)", "min = 3\nv = min", "facts = person(at=(0, 0))", "sin = 2\nv = sin + 1",
	"tan = 3\nc = box(1, 1, 1, color=tan)", "c = box(1, 1, 1, color=tan)", "round = box(1, 1, 1)\nv = round", "pi = box(1, 1, 1)", "x = box(1, 1, 1)\ny = x\nv = gap(x, y)", "a = box(1, 1, 1)\nb = a\ndel(b)\nv = a.x",
	"wide = box(1, 1, 1)\np = person(at=(0, 0))\ns = shot(0, 10, size=wide)", "sit = box(1, 1, 1)\np = person(sit, at=(0, 0))", "profile = 3\np = person(at=(0, 0))\ns = shot(0, 10, size=wide, view=profile)",
	"a = [box(1, 1, 1), box(1, 1, 1, at=(2, 0))]\nb = []\nc = [1]", "a = [box(1, 1, 1), 1]", "a = box(1, 1, 1)\nv = [t.x for t in [a, a | move(1, 0)]]", "def f(t) = t | move(1, 0)\na = box(1, 1, 1)\nb = [f(a) for i in range(3)]",
	"a = box(1, 1, 1)\nb = [a | move(i, 0) for i in range(3)]\nc = [x.x for x in [a]]", "p = person(at=(0, 0))\nq = p | pin(30, (1, 1))\nv = q.end", "s = 5\nv = s.start",
];
names.forEach((s, i) => add(`names ${i}`, s));

// ---------- names in other scripts: a model names things in its user's language ----------
const unicodeNames = ["\uc758\uc790", "\u30c6\u30fc\u30d6\u30eb", "\u0441\u0442\u043e\u043b", "\u03c4\u03c1\u03b1\u03c0\u03ad\u03b6\u03b9", "\u0928\u092e\u0938\u094d\u0924\u0947", "\u0e42\u0e15\u0e4a\u0e30", "\u0637\u0627\u0648\u0644\u0629", "\u0645\u064e\u0643\u062a\u0628", "caf\u00e9", "cafe\u0301", "\u216b", "x\u00b2", "\uff58\uff11", "x\u0661", "\u03a9mega", "\u01c5x", "\u02b0x", "\ufb01x", "x\u200dy", "\ud835\udcb3", "a\u0345b", "\ua66e"];
unicodeNames.forEach((n, i) => add(`unicode name ${i}`, `${n} = box(1, 1, 1)\nv = ${n}.x`));
add("unicode words", "p = person(\uc549\uae30, at=(0, 0))");
add("unicode colour", "a = box(1, 1, 1, color=\"\ube68\uac15\")");

// ---------- two runs: the second starts from the first's declarations ----------
const pairs = [
	["a = box(1, 1, 1)\nn = 3\ndef f(x) = box(x, x, x)", "b = f(n) | on(a)\nc = a | move(n, 0)"], ["a = box(1, 1, 1)", "a = box(1, 1, 1)"], ["a = box(1, 1, 1)", "a = a | move(1, 0)"], ["a = box(1, 1, 1)", "del(a)"],
	["a = box(1, 1, 1)", "a = person(at=(0, 0))"], ["p = person(at=(0, 0))", "p = p | pin(30, (1, 1))"], ["p = person(at=(0, 0))\ns = shot(0, 48, size=wide)", "s = s"], ["k = 2.5", "a = box(k, k, k)"],
	["f = sin", "v = f(30)"], ["l = [1, 2, 3]", "v = l[1] + len(l)"], ["w = zz", "v = w"], ["a = box(1, 1, 1)\nl = [a, 1]", "v = gap(l[0], a)"], ["p = person(at=(0, 0))", "s = shot(0, 10, size=wide, subjects=[p])"],
	["def seat(x) = box(0.5, 0.45, 0.5, at=(x, 0)); s1 = seat(1)", "s2 = seat(3)"], ["x = box(1, 1, 1)\ny = x\nz = box(1, 1, 1, at=(3, 0))", "v = gap(y, z)\ndel(y)"], ["p = person(at=(0, 0))\nq = p", "s = shot(0, 10, size=wide, subjects=[q])"],
	["a = box(1, 1, 1)\nl = [a, [a, 2]]", "a = a | move(1, 0)\nv = gap(l[1][0], a)"], ["x = 1e400", "v = x == x"], ["u = [b for a, b in [[1]]][0]", "v = u"], ["a = box(1, 1, 1)", "v = [a, zz] == [a, zz]"],
];
pairs.forEach(([b, s], i) => add(`pair ${i}`, s, b));

// ---------- combined: scripts drawn from the statement forms, naming only what they declared ----------
const okColors = ["red", "blue", "Gray", "wood", "\"#A0b0C0\"", "\"#abc\"", "tan", "pink", "navy", "beige"];
function combined() {
	const things = [], people = [], fns = [], lines = [];
	const thingName = () => (things.length && rnd() < 0.3 ? pick(things) : `${pick(["t", "u", "g"])}${Math.floor(rnd() * 5)}`);
	const forms = [
		() => { const n = thingName(); things.push(n); return `${n} = box(${num(0.1, 3)}, ${num(0.1, 2)}, ${num(0.1, 3)}, at=(${num(-5, 5)}, ${num(-5, 5)}), turn=${num(-180, 180, 0)}, color=${pick(okColors)})`; },
		() => { const n = thingName(); things.push(n); return `${n} = group([box(${num(0.2, 1)}, ${num(0.2, 1)}, ${num(0.2, 1)}, at=(${num(-1, 1)} + i * ${num(0.2, 1)}, ${num(0, 1)}, ${num(-1, 1)})) for i in range(${1 + Math.floor(rnd() * 4)})]) | at(${num(-4, 4)}, ${num(-4, 4)}) | turn(${num(0, 360, 0)})`; },
		() => { if (!things.length) return null; const n = thingName(); const base = pick(things); things.push(n); return `${n} = box(0.3, 0.3, 0.3) | on(${base}${rnd() < 0.3 ? `, gap=${num(0, 0.5)}` : ""})`; },
		() => { if (!things.length) return null; const n = thingName(); const of = pick(things); things.push(n); return `${n} = ${of} | ${pick(["move(1, 0)", "move(0.5, 0.2, -1)", "turn(45)", "at(2, 2)", "color(red)"])}`; },
		() => { const n = pick(["ana", "ben", "cy"]); people.push(n); const pins = []; let f = 0; for (let k = Math.floor(rnd() * 4); k > 0; k--) { f += 8 + Math.floor(rnd() * 40); pins.push(` | pin(${f}, ${things.length && rnd() < 0.3 ? pick(things) : `(${num(-4, 4)}, ${num(-4, 4)})`}${rnd() < 0.4 ? `, ${pick(["sit", "lie", "stand"])}` : ""}${rnd() < 0.3 ? `, face=${num(-180, 180, 0)}` : ""}${rnd() < 0.2 ? `, y=${num(0, 1)}` : ""})`); } return `${n} = person(${pick(["stand", "sit", "lie"])}, at=${things.length && rnd() < 0.3 ? pick(things) : `(${num(-4, 4)}, ${num(-4, 4)})`}, face=${num(-180, 180, 0)}, color=${pick(okColors)}${rnd() < 0.3 ? `, scale=${num(0.2, 3)}` : ""})${pins.join("")}`; },
		() => { if (!people.length) return null; return `${pick(["s1", "s2", "s3"])} = shot(${Math.floor(rnd() * 100)}, ${100 + Math.floor(rnd() * 200)}, size=${pick(sizes.slice(0, 20))}, view=${pick(views.slice(0, 10))}, level=${pick(levels.slice(0, 6))}${rnd() < 0.5 ? `, subjects=[${[...new Set([pick(people), pick(people)])].join(", ")}]` : ""}${rnd() < 0.3 ? `, side=${pick(["left", "right"])}` : ""}${rnd() < 0.3 ? `, lens=${pick([24, 35, 50])}` : ""})`; },
		() => `${pick(["s1", "s2", "s3"])} = shot(${Math.floor(rnd() * 40)}, ${60 + Math.floor(rnd() * 100)}, eye=(${num(-5, 5)}, ${num(0.5, 3)}, ${num(-5, 5)}), look=(0, 1, 0), lens=${pick([18, 24, 35, 50, 85])}) | key(${45 + Math.floor(rnd() * 10)}, eye=(${num(-5, 5)}, 1.5, ${num(-5, 5)}))`,
		() => `k${Math.floor(rnd() * 3)} = ${num(-3, 3)} * ${pick(["2", "pi", "sin(30)", "len([1, 2])", "max(1, 2)", "abs(-2)"])}`,
		() => { if (!things.length) return null; const n = pick(things); things.splice(things.indexOf(n), 1); return things.includes(n) ? null : `del(${n})`; },
		() => (things.length || people.length ? `facts(${pick([...things, ...people])})` : null),
		() => (things.length ? `x = gap(${pick(things)}, ${pick(things)})` : null),
		() => { const n = `f${Math.floor(rnd() * 2)}`; fns.push(n); return `def ${n}(x, z=${num(0, 2)}) = box(0.4, 0.4, 0.4, at=(x, z))`; },
		() => { if (!fns.length) return null; const n = thingName(); things.push(n); return `${n} = ${pick(fns)}(${num(-3, 3)})`; },
		() => (people.length ? `${(n => `${n} = ${n}`)(pick(people))} | pin(${300 + Math.floor(rnd() * 50)}, (${num(-4, 4)}, ${num(-4, 4)}))` : null),
	];
	for (let n = 3 + Math.floor(rnd() * 10); lines.length < n; ) { const line = pick(forms)(); if (line) lines.push(line); }
	return lines.join(rnd() < 0.2 ? "; " : "\n");
}
for (let i = 0; i < 200; i++) add(`combined ${i}`, combined());

// ---------- a deliberate error on each kind of line, at several places ----------
const good = ["t = box(1, 0.75, 0.6, at=(0, 0), color=wood)", "c = box(0.45, 0.45, 0.45) | at(0, -0.8)", "ana = person(stand, at=(2, 2))\n  | pin(40, c, sit, face=0)", "k = 3", "def row(n) = [box(0.2, 0.2, 0.2, at=(i, 4)) for i in range(n)]", "r = row(k)", "s = shot(0, 96, size=medium, subjects=[ana])"];
const bad = ["t = box(1, 0.75)", "c = box(0.45, 0.45, 0.45) | at(0)", "ana = person(stand, at=(2, 2))\n  | pin(40, c, sitt, face=0)", "k = 3 +", "def row(n) = [box(0.2, 0.2, 0.2, at=(i, 4)) for i in rnge(n)]", "r = row()", "s = shot(0, 96, size=medium, subjects=[anna])"];
for (let k = 0; k < good.length; k++) {
	add(`error at line kind ${k}`, good.map((g, j) => (j === k ? bad[j] : g)).join("\n"));
	add(`error at line kind ${k} after comments`, `# one\n# two\n\n${good.map((g, j) => (j === k ? bad[j] : g)).join("\n\n")}`);
}
add("all good lines", good.join("\n"));

// ---------- run them ----------
const out = cases.map(({ name, before, script }) => {
	let state = {};
	let beforeOut = null;
	if (before !== null) {
		const b = outcome(before, {});
		beforeOut = b.out;
		state = b.state ?? {};
	}
	return { name, before, script, beforeOut, js: outcome(script, state).out };
});
// non-ASCII text is written as \\u escapes, so the file is plain ASCII
const ascii = text => text.replace(/[\u007f-\uffff]/g, c => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`);
writeFileSync(join(here, "corpus.json"), `${ascii(JSON.stringify(out, null, 1))}\n`);
const errors = out.filter(c => !c.js.ok).length, crashes = out.filter(c => c.js.crash).length;
console.log(`${out.length} scripts: ${out.length - errors} declare, ${errors - crashes} script errors, ${crashes} other errors in the JavaScript`);
