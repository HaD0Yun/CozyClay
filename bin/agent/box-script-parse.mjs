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
export function parse(source) {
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
