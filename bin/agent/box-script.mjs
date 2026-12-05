// Box previs scene script: a small declarative language a box project's agent writes in one piece (box-script-tools.mjs
// runs it). Pure: text in, declarations out; no Studio here.
//
//   name = expr | op(...)      a thing, person or shot by name (declared again: replaced)
//   k = 2.5; def f(a, b=1) = expr; [expr for i in range(n) if c]; del(name); facts(name); gap(a, b)
//
// Values: numbers, strings, words (a bare name nothing else defines: stand, wide, ...), lists, things (boxes in a local
// frame around the middle of their underside), persons (a posture, a spot, pins) and shots. `a | f(x)` is `f(a, x)`.

export class ScriptError extends Error {
	constructor(message, line) { super(message); this.line = line; }
}

// ---------- tokens ----------
const PUNCT = new Set(["(", ")", "[", "]", ",", "=", "|", "+", "-", "*", "/", "%", ".", ":", "<", ">", "!"]);
function tokenize(source) {
	const out = [];
	let i = 0, line = 1, depth = 0;
	const push = (type, value) => out.push({ type, value, line });
	while (i < source.length) {
		const c = source[i];
		if (c === "#") { while (i < source.length && source[i] !== "\n") i++; continue; }
		if (c === "\n") {
			line++; i++;
			if (depth === 0) push("nl");
			continue;
		}
		if (c === " " || c === "\t" || c === "\r" || c === ";") { if (c === ";" && depth === 0) push("nl"); i++; continue; }
		if (c === "\\" && source[i + 1] === "\n") { i += 2; line++; continue; }
		if (/[0-9]/.test(c) || (c === "." && /[0-9]/.test(source[i + 1] ?? ""))) {
			const m = /^(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/.exec(source.slice(i));
			push("num", Number(m[0])); i += m[0].length; continue;
		}
		if (c === "\"" || c === "'") {
			let j = i + 1, text = "";
			while (j < source.length && source[j] !== c) { if (source[j] === "\n") throw new ScriptError("a string runs past the end of its line", line); text += source[j] === "\\" ? source[++j] : source[j]; j++; }
			if (j >= source.length) throw new ScriptError("a string is not closed", line);
			push("str", text); i = j + 1; continue;
		}
		const id = /^[\p{L}_][\p{L}\p{N}_]*/u.exec(source.slice(i));
		if (id) { push("id", id[0]); i += id[0].length; continue; }
		const two = source.slice(i, i + 2);
		if (["==", "!=", "<=", ">=", "**"].includes(two)) { push("op", two); i += 2; continue; }
		if (PUNCT.has(c)) {
			if (c === "(" || c === "[") depth++;
			if (c === ")" || c === "]") depth = Math.max(0, depth - 1);
			push("op", c); i++; continue;
		}
		throw new ScriptError(`unexpected character ${JSON.stringify(c)}`, line);
	}
	push("nl"); push("eof");
	// a line that starts with | continues the line before it (a pipe written over several lines)
	return out.filter((t, k) => !(t.type === "nl" && out.slice(k + 1).find(n => n.type !== "nl")?.value === "|"));
}

// ---------- parser ----------
function parse(source) {
	const toks = tokenize(source);
	let p = 0;
	const peek = (o = 0) => toks[p + o], next = () => toks[p++];
	const is = (v, o = 0) => peek(o).type === "op" && peek(o).value === v;
	const isId = (v, o = 0) => peek(o).type === "id" && peek(o).value === v;
	const expect = v => { const t = next(); if (t.type !== "op" || t.value !== v) throw new ScriptError(`expected "${v}" but found ${t.type === "eof" ? "the end" : JSON.stringify(t.value ?? "a line end")}`, t.line); return t; };
	const statements = [];
	while (peek().type !== "eof") {
		if (peek().type === "nl") { next(); continue; }
		const line = peek().line;
		let st;
		if (isId("def") && peek(1).type === "id") {
			next(); const name = next().value; expect("(");
			const params = [];
			while (!is(")")) {
				const t = next(); if (t.type !== "id") throw new ScriptError("a def's parameters are names", t.line);
				let fallback = null; if (is("=")) { next(); fallback = expr(); }
				params.push({ name: t.value, fallback });
				if (!is(")")) expect(",");
			}
			expect(")"); if (is(":")) next(); else expect("=");
			st = { kind: "def", name, params, body: expr(), line };
		} else if (peek().type === "id" && is("=", 1) && !is("=", 2)) {
			const name = next().value; next();
			st = { kind: "assign", name, value: expr(), line };
		} else st = { kind: "expr", value: expr(), line };
		const end = peek();
		if (end.type !== "nl" && end.type !== "eof") throw new ScriptError(`unexpected ${JSON.stringify(end.value)} after the statement`, end.line);
		st.endLine = toks[p - 1]?.line ?? line;
		statements.push(st);
	}
	return statements;

	function expr() { return pipe(); }
	function pipe() {
		let left = compare();
		while (is("|")) { const t = next(); const right = compare(); left = { k: "pipe", left, right, line: t.line }; }
		return left;
	}
	function compare() {
		let left = additive();
		while (peek().type === "op" && ["==", "!=", "<", ">", "<=", ">="].includes(peek().value)) { const op = next().value; left = { k: "bin", op, left, right: additive() }; }
		return left;
	}
	function additive() {
		let left = term();
		while (is("+") || is("-")) { const op = next().value; left = { k: "bin", op, left, right: term() }; }
		return left;
	}
	function term() {
		let left = unary();
		while (is("*") || is("/") || is("%")) { const op = next().value; left = { k: "bin", op, left, right: unary() }; }
		return left;
	}
	function unary() {
		if (is("-")) { next(); return { k: "neg", value: unary() }; }
		if (is("+")) { next(); return unary(); }
		return power();
	}
	function power() {
		const base = postfix();
		if (is("**")) { next(); return { k: "bin", op: "**", left: base, right: unary() }; }
		return base;
	}
	function postfix() {
		let node = primary();
		for (;;) {
			if (is("(")) { const t = next(); node = { k: "call", fn: node, ...args(")"), line: t.line }; }
			else if (is(".")) { next(); const t = next(); if (t.type !== "id") throw new ScriptError("a name comes after a dot", t.line); node = { k: "attr", of: node, name: t.value, line: t.line }; }
			else if (is("[")) { next(); const index = expr(); expect("]"); node = { k: "index", of: node, index }; }
			else return node;
		}
	}
	function args(close) {
		const pos = [], named = [];
		while (!is(close)) {
			if (peek().type === "nl") { next(); continue; }
			if (peek().type === "id" && is("=", 1) && !is("=", 2)) { const name = next().value; next(); named.push({ name, value: expr() }); }
			else pos.push(expr());
			if (!is(close)) expect(",");
		}
		expect(close);
		return { pos, named };
	}
	function primary() {
		const t = next();
		if (t.type === "num") return { k: "num", value: t.value };
		if (t.type === "str") return { k: "str", value: t.value };
		if (t.type === "id") {
			if (t.value === "True" || t.value === "true") return { k: "num", value: 1 };
			if (t.value === "False" || t.value === "false") return { k: "num", value: 0 };
			if (t.value === "None" || t.value === "null") return { k: "none" };
			return { k: "name", name: t.value, line: t.line };
		}
		if (t.type === "op" && t.value === "(") {
			if (is(")")) { next(); return { k: "list", items: [] }; }
			const first = expr();
			if (is(")")) { next(); return first; }
			const items = [first];
			while (is(",")) { next(); if (is(")")) break; items.push(expr()); }
			expect(")");
			return { k: "list", items };
		}
		if (t.type === "op" && t.value === "[") {
			if (is("]")) { next(); return { k: "list", items: [] }; }
			const first = expr();
			if (isId("for")) {
				const loops = [];
				while (isId("for")) {
					next(); const v = next(); if (v.type !== "id") throw new ScriptError("a name comes after for", v.line);
					const names = [v.value]; while (is(",")) { next(); names.push(next().value); }
					if (!isId("in")) throw new ScriptError("expected in", peek().line); next();
					const over = compare(); let cond = null;
					if (isId("if")) { next(); cond = compare(); }
					loops.push({ names, over, cond });
				}
				expect("]");
				return { k: "comp", body: first, loops };
			}
			const items = [first];
			while (is(",")) { next(); if (is("]")) break; items.push(expr()); }
			expect("]");
			return { k: "list", items };
		}
		throw new ScriptError(`unexpected ${t.type === "eof" ? "end" : t.type === "nl" ? "line end" : JSON.stringify(t.value)}`, t.line);
	}
}

// ---------- values ----------
const isNum = v => typeof v === "number" && Number.isFinite(v);
const word = w => ({ kind: "word", word: w });
const isWord = v => v?.kind === "word";
const isThing = v => v?.kind === "thing";
const isPerson = v => v?.kind === "person";
const isShot = v => v?.kind === "shot";
const rad = d => (d * Math.PI) / 180;
const round = v => Math.round(v * 1000) / 1000;
// local (x, z) turned by yaw deg: local +z goes to (sin, cos), local +x to (cos, -sin)
const yaw = (x, z, deg) => { const c = Math.cos(rad(deg)), s = Math.sin(rad(deg)); return [x * c + z * s, -x * s + z * c]; };

/** The world corners' box of a thing: { minx, maxx, miny, maxy, minz, maxz }. */
export function thingBounds(t) {
	const b = { minx: Infinity, maxx: -Infinity, miny: Infinity, maxy: -Infinity, minz: Infinity, maxz: -Infinity };
	for (const k of t.blocks) {
		for (const [cx, cz] of [[-1, -1], [-1, 1], [1, -1], [1, 1]]) {
			const [lx, lz] = yaw((cx * k.w) / 2, (cz * k.d) / 2, k.turn);
			const [wx, wz] = yaw(k.x + lx, k.z + lz, t.turn);
			b.minx = Math.min(b.minx, t.at.x + wx); b.maxx = Math.max(b.maxx, t.at.x + wx);
			b.minz = Math.min(b.minz, t.at.z + wz); b.maxz = Math.max(b.maxz, t.at.z + wz);
		}
		b.miny = Math.min(b.miny, t.at.y + k.y); b.maxy = Math.max(b.maxy, t.at.y + k.y + k.h);
	}
	return b;
}

// a thing's boxes in world terms: each with its underside middle and its turn
const worldBlocks = t => t.blocks.map(k => { const [wx, wz] = yaw(k.x, k.z, t.turn); return { ...k, x: t.at.x + wx, y: t.at.y + k.y, z: t.at.z + wz, turn: t.turn + k.turn }; });

/** One thing of several: the boxes kept where they are, the new spot the middle of their underside, turn 0. */
function groupOf(parts, line) {
	const blocks = parts.flatMap(p => { if (!isThing(p)) throw new ScriptError(`a group holds boxes, not ${describe(p)}`, line); return worldBlocks(p); });
	if (!blocks.length) throw new ScriptError("a group needs at least one box", line);
	const probe = { kind: "thing", blocks, at: { x: 0, y: 0, z: 0 }, turn: 0 }, b = thingBounds(probe);
	const at = { x: (b.minx + b.maxx) / 2, y: b.miny, z: (b.minz + b.maxz) / 2 };
	return { kind: "thing", at, turn: 0, blocks: blocks.map(k => ({ ...k, x: k.x - at.x, y: k.y - at.y, z: k.z - at.z })) };
}

function describe(v) {
	if (v === null || v === undefined) return "nothing";
	if (isNum(v)) return `the number ${round(v)}`;
	if (typeof v === "string") return `the text ${JSON.stringify(v)}`;
	if (Array.isArray(v)) return "a list";
	if (isWord(v)) return `the unknown name ${v.word}`;
	return `a ${v.kind}`;
}

const COLORS = { red: "#d23c32", blue: "#2f6fd0", yellow: "#e8c437", green: "#3f9d4a", purple: "#7d4bc0", orange: "#e8862d", white: "#f2f2f2", black: "#202020", gray: "#8a8a8a", grey: "#8a8a8a", brown: "#7a5232", beige: "#d9c7a5", pink: "#e58fb0", cyan: "#3fb7c9", navy: "#24346b", teal: "#2b8a85", tan: "#c8a878", cream: "#efe6cf", wood: "#8a5a3c" };
function colorOf(v, line) {
	if (v === undefined || v === null) return null;
	const text = isWord(v) ? v.word : v;
	if (typeof text !== "string") throw new ScriptError(`a colour is "#rrggbb" or a colour name, not ${describe(v)}`, line);
	if (/^#[0-9a-fA-F]{6}$/.test(text)) return text.toLowerCase();
	if (/^#[0-9a-fA-F]{3}$/.test(text)) return `#${[...text.slice(1)].map(ch => ch + ch).join("")}`.toLowerCase();
	const named = COLORS[text.toLowerCase().replace(/[\s_-]/g, "")];
	if (named) return named;
	throw new ScriptError(`unknown colour ${JSON.stringify(text)}: write "#rrggbb"`, line);
}

const POSTURES = ["stand", "sit", "lie"];
const SIZES = ["extreme close-up", "close-up", "medium close-up", "medium shot", "medium-wide shot", "wide shot", "extreme wide shot"];
const VIEWS = ["front", "front three-quarter", "profile", "rear three-quarter", "back"];
const LEVELS = ["ground", "low", "hip", "eye", "high", "overhead"];
// a framing word as written (wide, medium_wide, "medium-wide shot", close_up, ecu ...) -> the Studio's term
const squash = s => String(s).toLowerCase().replace(/[^a-z]/g, "");
function pickWord(v, list, what, line, aliases = {}) {
	const text = isWord(v) ? v.word : v;
	if (typeof text !== "string") throw new ScriptError(`${what} is one of ${list.join(", ")}, not ${describe(v)}`, line);
	const s = squash(text), hit = list.find(item => squash(item) === s || squash(item.replace(/ shot$/, "")) === s || squash(item.replace(/-up$/, "")) === s) ?? aliases[s];
	if (!hit) throw new ScriptError(`${what} is one of ${list.join(", ")}; got ${text}`, line);
	return hit;
}
const SIZE_ALIASES = { ws: "wide shot", ms: "medium shot", mws: "medium-wide shot", mcu: "medium close-up", cu: "close-up", ecu: "extreme close-up", ews: "extreme wide shot", ls: "wide shot", long: "wide shot", full: "medium-wide shot", establishing: "extreme wide shot" };
const VIEW_ALIASES = { side: "profile", threequarter: "front three-quarter", frontquarter: "front three-quarter", rear: "back", over: "rear three-quarter" };

const vocabOf = (list, aliases = {}) => new Set([...list.flatMap(item => [squash(item), squash(item.replace(/ shot$/, "")), squash(item.replace(/-up$/, ""))]), ...Object.keys(aliases)]);
const POSTURE_WORDS = vocabOf(POSTURES);
const WORDS = { person: POSTURE_WORDS, pin: POSTURE_WORDS, shot: new Set([...vocabOf(SIZES, SIZE_ALIASES), ...vocabOf(VIEWS, VIEW_ALIASES), ...vocabOf(LEVELS), "left", "right", "shot", "travel"]) };

function vec(v, n, what, line) {
	if (!Array.isArray(v) || !v.every(isNum) || !(Array.isArray(n) ? n.includes(v.length) : v.length === n)) throw new ScriptError(`${what} is a list of ${Array.isArray(n) ? n.join(" or ") : n} numbers, not ${describe(v)}`, line);
	return v;
}
const num = (v, what, line) => { if (!isNum(v)) throw new ScriptError(`${what} is a number, not ${describe(v)}`, line); return v; };
const intOf = (v, what, line) => { if (!isNum(v)) throw new ScriptError(`${what} is a frame number, not ${describe(v)}`, line); return Math.round(v); };

// ---------- evaluation ----------
/**
 * runScript(source, state) -> { decls: Map(name -> { value, line, source }), order: [names in order], deletes: [names],
 * queries: [{ kind, names, line }], vars, macros }. state: { vars, macros, decls (Map of the scene so far) }: what the
 * conversation declared before; the run works on copies, so a failed run leaves state as it was.
 */
export function runScript(source, state = {}) {
	const lines = String(source ?? "").split("\n");
	const statements = parse(String(source ?? ""));
	const vars = new Map(state.vars ?? []), macros = new Map(state.macros ?? []), decls = new Map(state.decls ?? []);
	const touched = [], deletes = [], queries = [];
	let line = 1;

	const lookup = name => {
		if (vars.has(name)) return vars.get(name);
		if (decls.has(name)) return decls.get(name).value;
		if (macros.has(name) || BUILTINS[name]) return { kind: "fn", name };
		if (MATH[name] !== undefined) return MATH[name];
		return word(name);
	};

	const scope = [];
	const read = name => { for (let k = scope.length - 1; k >= 0; k--) if (scope[k].has(name)) return scope[k].get(name); return lookup(name); };

	function ev(node) {
		switch (node.k) {
			case "num": return node.value;
			case "str": return node.value;
			case "none": return null;
			case "name": return read(node.name);
			case "neg": { const v = ev(node.value); return -num(v, "a minus sign's value", line); }
			case "list": return node.items.map(ev);
			case "comp": {
				const out = [];
				const loop = (k) => {
					if (k === node.loops.length) { out.push(ev(node.body)); return; }
					const { names, over, cond } = node.loops[k], items = ev(over);
					if (!Array.isArray(items)) throw new ScriptError(`for ... in needs a list, not ${describe(items)}`, line);
					for (const item of items) {
						const frame = new Map();
						if (names.length === 1) frame.set(names[0], item); else names.forEach((n, i) => frame.set(n, item?.[i]));
						scope.push(frame);
						try { if (!cond || truthy(ev(cond))) loop(k + 1); } finally { scope.pop(); }
						if (out.length > 2000) throw new ScriptError("a list past 2000 items", line);
					}
				};
				loop(0);
				return out;
			}
			case "bin": return binary(node.op, ev(node.left), ev(node.right));
			case "attr": return attr(ev(node.of), node.name);
			case "index": {
				const of = ev(node.of), i = ev(node.index);
				if (!Array.isArray(of)) throw new ScriptError(`[ ] reads a list, not ${describe(of)}`, line);
				const k = Math.round(num(i, "an index", line)), at = k < 0 ? of.length + k : k;
				if (at < 0 || at >= of.length) throw new ScriptError(`index ${k} is outside a list of ${of.length}`, line);
				return of[at];
			}
			case "call": { const arg = argOf(node.fn); return call(node.fn, node.pos.map(arg), Object.fromEntries(node.named.map(a => [a.name, arg(a.value)]))); }
			case "pipe": {
				const left = ev(node.left), right = node.right;
				if (right.k === "call") { const arg = argOf(right.fn); return call(right.fn, [left, ...right.pos.map(arg)], Object.fromEntries(right.named.map(a => [a.name, arg(a.value)]))); }
				return call(right, [left], {});
			}
			default: throw new ScriptError("cannot read this expression", line);
		}
	}
	// a bare word a built-in takes (stand, wide, profile ...) stays that word as its argument, even where the script
	// named a thing so (a nightstand called stand)
	const argOf = fnNode => {
		const vocab = fnNode?.k === "name" && !macros.has(fnNode.name) ? WORDS[fnNode.name] : null;
		return vocab ? node => (node.k === "name" && vocab.has(squash(node.name)) && !scope.some(f => f.has(node.name)) ? word(node.name) : ev(node)) : ev;
	};
	const truthy = v => (Array.isArray(v) ? v.length > 0 : Boolean(v));
	function binary(op, a, b) {
		if (op === "+" && Array.isArray(a) && Array.isArray(b)) {
			// a list of things plus another: one list; two points: added coordinate by coordinate
			if (a.length === b.length && a.every(isNum) && b.every(isNum)) return a.map((v, i) => v + b[i]);
			return [...a, ...b];
		}
		if ((op === "*" || op === "/") && Array.isArray(a) && a.every(isNum) && isNum(b)) return a.map(v => (op === "*" ? v * b : v / b));
		if (op === "-" && Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every(isNum) && b.every(isNum)) return a.map((v, i) => v - b[i]);
		if (op === "==") return Number(JSON.stringify(a) === JSON.stringify(b));
		if (op === "!=") return Number(JSON.stringify(a) !== JSON.stringify(b));
		num(a, `the left side of ${op}`, line); num(b, `the right side of ${op}`, line);
		switch (op) {
			case "+": return a + b; case "-": return a - b; case "*": return a * b;
			case "/": if (b === 0) throw new ScriptError("division by zero", line); return a / b;
			case "%": return ((a % b) + b) % b; case "**": return a ** b;
			case "<": return Number(a < b); case ">": return Number(a > b); case "<=": return Number(a <= b); case ">=": return Number(a >= b);
		}
		throw new ScriptError(`unknown operator ${op}`, line);
	}
	function attr(v, name) {
		if (isThing(v)) {
			const b = thingBounds(v);
			const fields = { x: v.at.x, y: v.at.y, z: v.at.z, bottom: b.miny, top: b.maxy, w: b.maxx - b.minx, h: b.maxy - b.miny, d: b.maxz - b.minz, minx: b.minx, maxx: b.maxx, minz: b.minz, maxz: b.maxz, turn: v.turn, spot: [v.at.x, v.at.z] };
			if (name in fields) return fields[name];
			throw new ScriptError(`a thing has x, y, z, top, w, h, d, minx, maxx, minz, maxz, turn and spot, not .${name}`, line);
		}
		if (isPerson(v)) {
			const last = v.pins.at(-1);
			const fields = { x: v.at.x, z: v.at.z, face: v.face, spot: [v.at.x, v.at.z], end: last ? [last.x, last.z] : [v.at.x, v.at.z] };
			if (name in fields) return fields[name];
			throw new ScriptError(`a person has x, z, face, spot and end (the last pin's spot), not .${name}`, line);
		}
		if (isShot(v) && (name === "start" || name === "end")) return v[name];
		if (Array.isArray(v) && ["x", "y", "z"].includes(name)) { const i = v.length === 2 ? { x: 0, z: 1 }[name] : { x: 0, y: 1, z: 2 }[name]; if (i !== undefined && isNum(v[i])) return v[i]; }
		throw new ScriptError(`${describe(v)} has no .${name}`, line);
	}

	function call(fnNode, pos, named) {
		const fn = fnNode.k ? ev(fnNode) : fnNode;
		const name = fn?.kind === "fn" ? fn.name : isWord(fn) ? fn.word : null;
		if (name && macros.has(name)) {
			const m = macros.get(name), frame = new Map();
			m.params.forEach((param, i) => {
				const v = i < pos.length ? pos[i] : Object.hasOwn(named, param.name) ? named[param.name] : param.fallback ? ev(param.fallback) : undefined;
				if (v === undefined) throw new ScriptError(`${name}() needs ${param.name}`, line);
				frame.set(param.name, v);
			});
			if (scope.length > 64) throw new ScriptError(`${name}() calls itself too deep`, line);
			scope.push(frame);
			try { return ev(m.body); } finally { scope.pop(); }
		}
		if (name && BUILTINS[name]) return BUILTINS[name](pos, named, { line, decls, deletes, queries, ev });
		if (typeof fn === "function") return fn(...pos.map(v => num(v, "a math argument", line)));
		throw new ScriptError(`${name ? `${name} is no function here` : `${describe(fn)} cannot be called`}: the script's functions are box, group, person, pin, shot, key, at, move, turn, on, color, del, facts, gap and your own defs`, line);
	}

	for (const st of statements) {
		line = st.line;
		try {
			if (st.kind === "def") { if (BUILTINS[st.name]) throw new ScriptError(`${st.name} is a built-in name`, line); macros.set(st.name, { params: st.params, body: st.body }); continue; }
			const value = ev(st.value);
			if (st.kind === "expr") continue;
			const text = lines.slice(st.line - 1, st.endLine).join("\n").trim();
			let v = value;
			if (Array.isArray(v) && v.length && v.every(isThing)) v = groupOf(v, line);
			if (isThing(v) || isPerson(v) || isShot(v)) {
				if (BUILTINS[st.name]) throw new ScriptError(`${st.name} is a built-in name: pick another`, line);
				vars.delete(st.name);
				const before = decls.get(st.name)?.value;
				if (before && before.kind !== v.kind) throw new ScriptError(`${st.name} is already a ${before.kind}: del(${st.name}) first or pick another name`, line);
				decls.set(st.name, { value: v, line: st.line, source: text });
				const at = deletes.indexOf(st.name); if (at >= 0) deletes.splice(at, 1);
				if (!touched.includes(st.name)) touched.push(st.name);
			} else {
				if (decls.has(st.name)) throw new ScriptError(`${st.name} is a ${decls.get(st.name).value.kind} in the scene: a plain value needs another name`, line);
				vars.set(st.name, v);
			}
		} catch (error) {
			if (error instanceof ScriptError) { if (!error.line) error.line = line; throw error; }
			throw new ScriptError(error?.message ?? String(error), line);
		}
	}
	for (const name of deletes) decls.delete(name);
	return { decls, touched, deletes, queries, vars, macros };
}

const MATH = { pi: Math.PI, sin: d => Math.sin(rad(d)), cos: d => Math.cos(rad(d)), tan: d => Math.tan(rad(d)), atan2: (y, x) => (Math.atan2(y, x) * 180) / Math.PI, sqrt: Math.sqrt, abs: Math.abs, floor: Math.floor, ceil: Math.ceil, round: Math.round };

// ---------- built-in functions ----------
function thingArg(v, ctx, what = "this") {
	if (isThing(v)) return v;
	if (Array.isArray(v) && v.length && v.every(isThing)) return groupOf(v, ctx.line);
	throw new ScriptError(`${what} needs a thing (a box or a group), not ${describe(v)}`, ctx.line);
}
// at=(x, z) or (x, y, z), or a thing's spot
function spotOf(v, ctx, what) {
	if (isThing(v)) return { x: v.at.x, y: thingBounds(v).maxy, z: v.at.z, onTop: true };
	if (isPerson(v)) { const last = v.pins.at(-1); return last ? { x: last.x, z: last.z } : { x: v.at.x, z: v.at.z }; }
	const p = vec(v, [2, 3], what, ctx.line);
	return p.length === 2 ? { x: p[0], z: p[1] } : { x: p[0], y: p[1], z: p[2] };
}
const allowed = (named, keys, fn, line) => { for (const k of Object.keys(named)) if (!keys.includes(k)) throw new ScriptError(`${fn}() takes ${keys.length ? keys.map(x => `${x}=`).join(", ") : "no named values"}, not ${k}=`, line); };

const BUILTINS = {
	box(pos, named, ctx) {
		allowed(named, ["at", "turn", "color", "colour", "w", "h", "d", "size"], "box", ctx.line);
		let [w, h, d] = named.size ? vec(named.size, 3, "size", ctx.line) : [pos[0] ?? named.w, pos[1] ?? named.h, pos[2] ?? named.d];
		w = num(w, "a box's width", ctx.line); h = num(h, "a box's height", ctx.line); d = num(d, "a box's depth", ctx.line);
		if (!(w > 0 && h > 0 && d > 0)) throw new ScriptError("a box's width, height and depth are above 0", ctx.line);
		if (w > 60 || h > 30 || d > 60) throw new ScriptError("a box is at most 60 m wide or deep and 30 m tall", ctx.line);
		const spot = named.at ?? pos[named.size ? 0 : 3];
		const at = spot === undefined ? { x: 0, y: 0, z: 0 } : (() => { const s = spotOf(spot, ctx, "a box's at"); return { x: s.x, y: s.y ?? 0, z: s.z }; })();
		return { kind: "thing", at, turn: named.turn === undefined ? 0 : num(named.turn, "turn", ctx.line), blocks: [{ w, h, d, x: 0, y: 0, z: 0, turn: 0, color: colorOf(named.color ?? named.colour, ctx.line) }] };
	},
	group(pos, named, ctx) {
		allowed(named, ["at", "turn"], "group", ctx.line);
		const items = pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos;
		let g = groupOf(items.flat(), ctx.line);
		if (named.at !== undefined) g = BUILTINS.at([g, named.at], {}, ctx);
		if (named.turn !== undefined) g = { ...g, turn: g.turn + num(named.turn, "turn", ctx.line) };
		return g;
	},
	at(pos, named, ctx) {
		allowed(named, [], "at", ctx.line);
		const [target, ...rest] = pos, spot = spotOf(rest.length === 1 ? rest[0] : rest, ctx, "at's place");
		if (isPerson(target)) return { ...target, at: { x: spot.x, z: spot.z } };
		const t = thingArg(target, ctx, "at()");
		return { ...t, at: { x: spot.x, y: spot.y ?? t.at.y, z: spot.z } };
	},
	move(pos, named, ctx) {
		allowed(named, [], "move", ctx.line);
		const [target, ...rest] = pos, d = vec(rest.length === 1 ? rest[0] : rest, [2, 3], "move's offset (dx, dz) or (dx, dy, dz)", ctx.line);
		const [dx, dy, dz] = d.length === 2 ? [d[0], 0, d[1]] : d;
		if (isPerson(target)) return { ...target, at: { x: target.at.x + dx, z: target.at.z + dz } };
		const t = thingArg(target, ctx, "move()");
		return { ...t, at: { x: t.at.x + dx, y: t.at.y + dy, z: t.at.z + dz } };
	},
	turn(pos, named, ctx) {
		allowed(named, [], "turn", ctx.line);
		const [target, deg] = pos;
		num(deg, "turn's degrees", ctx.line);
		if (isPerson(target)) return { ...target, face: target.face + deg };
		const t = thingArg(target, ctx, "turn()");
		return { ...t, turn: t.turn + deg };
	},
	on(pos, named, ctx) {
		allowed(named, ["gap", "at"], "on", ctx.line);
		const [target, base] = pos, t = thingArg(target, ctx, "on()");
		const b = isThing(base) ? base : thingArg(base, ctx, "on()'s base");
		const placed = named.at !== undefined ? BUILTINS.at([t, named.at], {}, ctx) : t;
		const lowest = thingBounds({ ...placed, at: { ...placed.at, y: 0 } }).miny;
		return { ...placed, at: { ...placed.at, y: thingBounds(b).maxy - lowest + (named.gap === undefined ? 0 : num(named.gap, "gap", ctx.line)) } };
	},
	color(pos, named, ctx) {
		allowed(named, [], "color", ctx.line);
		const t = pos[0];
		if (isPerson(t)) return { ...t, color: colorOf(pos[1], ctx.line) };
		const thing = thingArg(t, ctx, "color()"), c = colorOf(pos[1], ctx.line);
		return { ...thing, blocks: thing.blocks.map(k => ({ ...k, color: c })) };
	},
	person(pos, named, ctx) {
		allowed(named, ["at", "face", "posture", "color", "colour", "scale"], "person", ctx.line);
		let posture = named.posture, spot = named.at;
		for (const v of pos) { if (isWord(v) || typeof v === "string") posture = v; else if (spot === undefined) spot = v; }
		const p = posture === undefined ? "stand" : pickWord(posture, POSTURES, "a posture", ctx.line);
		if (spot === undefined) throw new ScriptError("person() needs at=(x, z)", ctx.line);
		const s = spotOf(spot, ctx, "a person's at");
		const scale = named.scale === undefined ? null : num(named.scale, "scale", ctx.line);
		if (scale !== null && (scale < 0.2 || scale > 3)) throw new ScriptError("a person's scale is 0.2 to 3", ctx.line);
		return { kind: "person", posture: p, at: { x: s.x, z: s.z }, face: named.face === undefined ? 0 : num(named.face, "face", ctx.line), color: colorOf(named.color ?? named.colour, ctx.line), scale, pins: [] };
	},
	pin(pos, named, ctx) {
		allowed(named, ["face", "y", "posture", "at", "frame"], "pin", ctx.line);
		const [who, ...rest] = pos;
		if (!isPerson(who)) throw new ScriptError(`pin() goes on a person (person(...) | pin(frame, ...)), not ${describe(who)}`, ctx.line);
		let frame = named.frame, spot = named.at, posture = named.posture;
		for (const v of rest) {
			if (frame === undefined && isNum(v)) frame = v;
			else if (isWord(v) || typeof v === "string") posture = v;
			else spot = v;
		}
		frame = intOf(frame, "a pin's frame", ctx.line);
		const last = who.pins.at(-1);
		if (frame < 0) throw new ScriptError("a pin's frame is 0 or later", ctx.line);
		// a pin at frame 0 is the person's start: its spot, posture and facing
		if (frame === 0) {
			if (last) throw new ScriptError("pin(0, ...) comes before the other pins", ctx.line);
			const s = spot === undefined ? who.at : spotOf(spot, ctx, "a pin's place");
			return { ...who, at: { x: s.x, z: s.z }, ...(posture !== undefined ? { posture: pickWord(posture, POSTURES, "a posture", ctx.line) } : {}), ...(named.face !== undefined ? { face: num(named.face, "face", ctx.line) } : {}) };
		}
		if (last && frame <= last.frame) throw new ScriptError(`pins go in frame order: ${frame} comes after ${last.frame}`, ctx.line);
		const from = last ?? { x: who.at.x, z: who.at.z };
		const s = spot === undefined ? { x: from.x, z: from.z } : spotOf(spot, ctx, "a pin's place");
		const pin = { frame, x: s.x, z: s.z };
		if (posture !== undefined) pin.posture = pickWord(posture, POSTURES, "a posture", ctx.line);
		if (named.face !== undefined) pin.face = num(named.face, "face", ctx.line);
		if (named.y !== undefined) pin.y = num(named.y, "y", ctx.line);
		return { ...who, pins: [...who.pins, pin] };
	},
	shot(pos, named, ctx) {
		allowed(named, ["start", "end", "subjects", "eye", "look", "lens", "size", "view", "level", "side", "over"], "shot", ctx.line);
		const start = intOf(named.start ?? pos[0], "a shot's start frame", ctx.line), end = intOf(named.end ?? pos[1], "a shot's end frame", ctx.line);
		if (start < 0 || end <= start) throw new ScriptError(`a shot runs from start to a later end (end not included): got ${start} to ${end}`, ctx.line);
		const subjects = named.subjects === undefined ? null : (Array.isArray(named.subjects) ? named.subjects : [named.subjects]).map(s => subjectName(s, ctx));
		const lens = named.lens === undefined ? null : num(named.lens, "lens", ctx.line);
		const shot = { kind: "shot", start, end, subjects, keys: [] };
		if (named.eye !== undefined || named.look !== undefined) {
			if (named.eye === undefined || named.look === undefined) throw new ScriptError("a fixed camera needs both eye=(x, y, z) and look=(x, y, z)", ctx.line);
			shot.exact = { position: xyz(vec(named.eye, 3, "eye", ctx.line)), lookAt: xyz(vec(named.look, 3, "look", ctx.line)), focalMm: lens ?? 35 };
		} else {
			if (named.size === undefined) throw new ScriptError("a shot needs eye= and look= (a fixed camera) or size= (framed from its subjects)", ctx.line);
			shot.intent = { size: pickWord(named.size, SIZES, "size", ctx.line, SIZE_ALIASES) };
			if (named.view !== undefined) shot.intent.view = pickWord(named.view, VIEWS, "view", ctx.line, VIEW_ALIASES);
			if (named.level !== undefined) shot.intent.level = pickWord(named.level, LEVELS, "level", ctx.line);
			if (named.side !== undefined) shot.intent.side = pickWord(named.side, ["left", "right"], "side", ctx.line);
			if (lens !== null) shot.intent.focalMm = lens;
			if (named.over !== undefined) shot.over = pickWord(named.over, ["shot", "travel"], "over", ctx.line);
		}
		return shot;
	},
	key(pos, named, ctx) {
		allowed(named, ["frame", "eye", "look", "lens"], "key", ctx.line);
		const [s, f] = pos;
		if (!isShot(s) || !s.exact) throw new ScriptError("key() goes on a shot with a fixed camera (eye=, look=)", ctx.line);
		const frame = intOf(named.frame ?? f, "a key's frame", ctx.line);
		if (frame <= s.start || frame >= s.end) throw new ScriptError(`a key's frame lies inside its shot, after its start: ${s.start + 1} to ${s.end - 1}`, ctx.line);
		const prev = s.keys.at(-1) ?? s.exact;
		const k = { frame, position: named.eye === undefined ? prev.position : xyz(vec(named.eye, 3, "eye", ctx.line)), lookAt: named.look === undefined ? prev.lookAt : xyz(vec(named.look, 3, "look", ctx.line)), focalMm: named.lens === undefined ? prev.focalMm : num(named.lens, "lens", ctx.line) };
		return { ...s, keys: [...s.keys, k].sort((a, b) => a.frame - b.frame) };
	},
	del(pos, named, ctx) {
		for (const v of pos) {
			const name = declName(v, ctx);
			if (!ctx.decls.has(name)) throw new ScriptError(`del(${name}): no thing, person or shot of that name`, ctx.line);
			ctx.decls.delete(name);
			if (!ctx.deletes.includes(name)) ctx.deletes.push(name);
		}
		return null;
	},
	facts(pos, named, ctx) { ctx.queries.push({ kind: "facts", names: pos.map(v => declName(v, ctx)), line: ctx.line }); return null; },
	gap(pos, named, ctx) {
		const [a, b] = pos.map(v => thingArg(v, ctx, "gap()"));
		const A = thingBounds(a), B = thingBounds(b);
		const dx = Math.max(0, A.minx - B.maxx, B.minx - A.maxx), dy = Math.max(0, A.miny - B.maxy, B.miny - A.maxy), dz = Math.max(0, A.minz - B.maxz, B.minz - A.maxz);
		const value = Math.hypot(dx, dy, dz);
		ctx.queries.push({ kind: "gap", text: `gap(${pos.map(v => nameOfValue(v, ctx) ?? "?").join(", ")}) = ${round(value)} m${value === 0 ? " (their boxes touch or overlap)" : ""}`, line: ctx.line });
		return value;
	},
	range(pos, named, ctx) {
		const [a, b, c] = pos.map(v => num(v, "range's bounds", ctx.line));
		const [start, stop, step] = pos.length === 1 ? [0, a, 1] : [a, b, c ?? 1];
		if (step === 0) throw new ScriptError("range's step is not 0", ctx.line);
		const out = []; for (let v = start; step > 0 ? v < stop : v > stop; v += step) { out.push(v); if (out.length > 2000) throw new ScriptError("a range past 2000 items", ctx.line); }
		return out;
	},
	len(pos, named, ctx) { if (!Array.isArray(pos[0])) throw new ScriptError("len() reads a list", ctx.line); return pos[0].length; },
	min(pos, named, ctx) { const v = (pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos).map(x => num(x, "min's values", ctx.line)); return Math.min(...v); },
	max(pos, named, ctx) { const v = (pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos).map(x => num(x, "max's values", ctx.line)); return Math.max(...v); },
};
BUILTINS.colour = BUILTINS.color;

const xyz = ([x, y, z]) => ({ x, y, z });
function declName(v, ctx) {
	if (isWord(v)) return v.word;
	if (typeof v === "string") return v;
	const name = nameOfValue(v, ctx);
	if (name) return name;
	throw new ScriptError(`this needs a name of the scene, not ${describe(v)}`, ctx.line);
}
function nameOfValue(v, ctx) {
	if (isWord(v)) return v.word;
	for (const [name, d] of ctx.decls) if (d.value === v) return name;
	return null;
}
function subjectName(v, ctx) {
	const name = declName(v, ctx);
	const d = ctx.decls.get(name);
	if (!d || !(isPerson(d.value) || isThing(d.value))) throw new ScriptError(`a shot's subjects are people (or things) declared before it; ${name} is ${d ? `a ${d.value.kind}` : "not declared"}`, ctx.line);
	return name;
}

/** The scene's boxes as sculpt parts around the thing's spot (the recipe the Studio draws): [{ id, shape, size, position, rotation, color }]. */
export function thingRecipe(t) {
	return {
		version: 1,
		parts: t.blocks.map((k, i) => ({ id: `b${i + 1}`, shape: "box", size: [round(k.w), round(k.h), round(k.d)], position: [round(k.x), round(k.y + k.h / 2), round(k.z)], ...(k.turn ? { rotation: [0, round(k.turn), 0] } : {}), ...(k.color ? { color: k.color } : {}) })),
	};
}
