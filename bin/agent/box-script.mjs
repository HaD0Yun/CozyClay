// Box previs scene script: a small declarative language a box project's agent writes in one piece (box-script-tools.mjs
// runs it). Pure: text in, declarations out; no Studio here.
//
//   name = expr | op(...)      a thing, person or shot by name (declared again: replaced)
//   k = 2.5; def f(a, b=1) = expr; [expr for i in range(n) if c]; del(name); facts(name); gap(a, b)
//
// Values: numbers, strings, words (a bare name nothing else defines: stand, wide, ...), lists, things (boxes in a local
// frame around the middle of their underside), persons (a posture, a spot, pins) and shots. `a | f(x)` is `f(a, x)`.

import { ScriptError, parse } from "./box-script-parse.mjs";
import { isNum, word, isWord, isThing, isPerson, isShot, rad, thingBounds, groupOf, describe, squash, WORDS, num } from "./box-script-values.mjs";
import { BUILTINS } from "./box-script-builtins.mjs";
export { ScriptError } from "./box-script-parse.mjs";
export { thingBounds, thingRecipe } from "./box-script-values.mjs";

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
