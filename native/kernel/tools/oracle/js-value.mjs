// JS values as plain JSON and back, for the motion oracle and its module traces. Plain JSON cannot hold what the motion
// engine's values hold, so these forms stand for them (an object whose only key is "$" is always one of them):
//   {"$":"inf"} {"$":"-inf"} {"$":"nan"} {"$":"-0"} {"$":"undef"} (undefined in an array; an object's undefined field is left out)
//   {"$":"f32","v":[...]} and likewise f64, u8, i32 ... (a typed array; f32 values are written as the exact doubles)
//   {"$":"map","v":[[key, value], ...]}  {"$":"set","v":[...]}  in insertion order
//   {"$":"fn","n":"name","slot":k}  a function; slot: the recorded calls of it in the trace sample (see trace.mjs), absent when not recorded
//   {"$":"ref","to":"path"}  the same object again, met first at that path ("" the sample's root, then /key or /index steps)
//   {"$":"ref","in":"path"}  an object of another tree (a trace sample's "in": what a recorded call of a given function
//                            returned that is a part of the call's own inputs)
//   {"$":"sym","n":"desc"} a symbol value; a symbol KEY is written as the key "@@desc"
//   {"$":"big","n":"digits"} a bigint (the engine has none; listed for completeness)
// Objects keep their key order. encode() never throws on a value it does not know: it writes {"$":"?","t":typeof}.
const TYPED = { Float32Array: "f32", Float64Array: "f64", Uint8Array: "u8", Int8Array: "i8", Uint16Array: "u16", Int16Array: "i16", Uint32Array: "u32", Int32Array: "i32", Uint8ClampedArray: "u8c" };
const CTOR = Object.fromEntries(Object.entries(TYPED).map(([k, v]) => [v, globalThis[k]]));

export function num(x) {
	if (Number.isNaN(x)) return { $: "nan" };
	if (x === Infinity) return { $: "inf" };
	if (x === -Infinity) return { $: "-inf" };
	if (x === 0 && 1 / x < 0) return { $: "-0" };
	return x;
}

/** value -> JSON-able. opts.fn(f, path) -> extra fields for a function ({ slot }); opts.shared: keep refs (default true);
 *  opts.known: Map object -> path of another tree (written {"$":"ref","in":path}); opts.paths: a Map that gets object ->
 *  path for every object written; opts.unwrap(object) -> the object a proxy stands for (trace.mjs watches reads through proxies);
 *  opts.typed(array, tag) -> a form to write for a typed array instead of its values ({"$":"f32","bin":[offset, count]}:
 *  its values in a side file, see oracle.mjs), or undefined to write the values. */
export function encode(value, opts = {}) {
	const seen = new Map(), shared = opts.shared !== false;
	const go = (v, path) => {
		if (v === null) return null;
		switch (typeof v) {
			case "number": return num(v);
			case "string": case "boolean": return v;
			case "undefined": return { $: "undef" };
			case "bigint": return { $: "big", n: String(v) };
			case "symbol": return { $: "sym", n: v.description ?? "" };
			case "function": return { $: "fn", n: v.name ?? "", ...(opts.fn ? opts.fn(v, path) : {}) };
			case "object": break;
			default: return { $: "?", t: typeof v };
		}
		if (opts.unwrap) v = opts.unwrap(v);
		if (opts.known?.has(v)) return { $: "ref", in: opts.known.get(v) };
		if (seen.has(v)) return { $: "ref", to: seen.get(v) };
		if (shared) seen.set(v, path);
		opts.paths?.set(v, path);
		const tag = TYPED[v.constructor?.name];
		if (tag && ArrayBuffer.isView(v)) return opts.typed?.(v, tag) ?? { $: tag, v: Array.from(v, num) };
		if (Array.isArray(v)) return v.map((x, i) => go(x, `${path}/${i}`));
		if (v instanceof Map) return { $: "map", v: [...v].map(([k, x], i) => [go(k, `${path}/k${i}`), go(x, `${path}/${i}`)]) };
		if (v instanceof Set) return { $: "set", v: [...v].map((x, i) => go(x, `${path}/${i}`)) };
		const out = {};
		for (const k of Reflect.ownKeys(v)) {
			const d = Object.getOwnPropertyDescriptor(v, k);
			if (!d.enumerable && typeof k !== "symbol") continue;
			const x = "value" in d ? d.value : d.get?.call(v);
			if (x === undefined) continue;
			const name = typeof k === "symbol" ? `@@${k.description ?? ""}` : k;
			out[name] = go(x, `${path}/${name}`);
		}
		return out;
	};
	return go(value, "");
}

/** JSON-able -> value. opts.fn(node) -> the function to put where a {"$":"fn"} stands; opts.symbols: { desc: symbol };
 *  opts.refIn(path) -> the object a {"$":"ref","in":path} stands for;
 *  opts.bin(tag, [offset, count]) -> the values of a typed array written to a side file; opts.at: a Map that gets
 *  path -> object for every object, array, map, set and typed array made (the paths refs name). */
export function decode(json, opts = {}) {
	const at = new Map(), refs = [];
	const go = (v, path) => {
		if (v === null || typeof v !== "object") return v;
		if (Array.isArray(v)) { const out = []; at.set(path, out); v.forEach((x, i) => { out[i] = go(x, `${path}/${i}`); }); return out; }
		const t = v.$;
		if (typeof t === "string" && (Object.keys(v).length === 1 || ["f32", "f64", "u8", "i8", "u16", "i16", "u32", "i32", "u8c", "map", "set", "fn", "ref", "sym", "big", "?"].includes(t))) {
			switch (t) {
				case "inf": return Infinity;
				case "-inf": return -Infinity;
				case "nan": return NaN;
				case "-0": return -0;
				case "undef": return undefined;
				case "big": return BigInt(v.n);
				case "sym": return opts.symbols?.[v.n] ?? Symbol(v.n);
				case "fn": return opts.fn ? opts.fn(v, path) : () => { throw new Error(`no function for ${path}`); };
				case "ref": { if (v.in !== undefined) return opts.refIn(v.in); const holder = {}; refs.push([holder, v.to]); return holder; }
				case "map": { const m = new Map(); at.set(path, m); v.v.forEach(([k, x], i) => m.set(go(k, `${path}/k${i}`), go(x, `${path}/${i}`))); return m; }
				case "set": { const s = new Set(); at.set(path, s); v.v.forEach((x, i) => s.add(go(x, `${path}/${i}`))); return s; }
				case "?": return undefined;
				default: if (CTOR[t]) { const vals = v.bin ? opts.bin(t, v.bin) : v.v, a = new CTOR[t](vals.length); vals.forEach((x, i) => { a[i] = go(x, ""); }); at.set(path, a); return a; }
			}
		}
		const out = {}; at.set(path, out);
		for (const [k, x] of Object.entries(v)) {
			const val = go(x, `${path}/${k}`);
			if (k.startsWith("@@") && opts.symbols?.[k.slice(2)]) out[opts.symbols[k.slice(2)]] = val; else out[k] = val;
		}
		return out;
	};
	const root = go(json, "");
	if (opts.at) for (const [p, o] of at) opts.at.set(p, o);
	// a ref stands for the object first met at its path: put that object in its place
	if (refs.length) {
		const byHolder = new Map(refs.map(([h, to]) => [h, to]));
		const fix = (v, seen = new Set()) => {
			if (v === null || typeof v !== "object" || seen.has(v) || ArrayBuffer.isView(v)) return;
			seen.add(v);
			const swap = x => (byHolder.has(x) ? at.get(byHolder.get(x)) : x);
			if (v instanceof Map) { for (const [k, x] of [...v]) { const k2 = swap(k), x2 = swap(x); if (k2 !== k) v.delete(k); v.set(k2, x2); fix(k2, seen); fix(x2, seen); } return; }
			if (v instanceof Set) { for (const x of [...v]) { const x2 = swap(x); if (x2 !== x) { v.delete(x); v.add(x2); } fix(x2, seen); } return; }
			for (const k of Reflect.ownKeys(v)) { const x = v[k], x2 = swap(x); if (x2 !== x) v[k] = x2; fix(x2, seen); }
		};
		fix(root);
	}
	return root;
}
