// Module traces of the motion engine, taken while the oracle (oracle.mjs --trace <dir>) builds its corpus: for every
// exported function of every engine module, a pool of recorded calls (inputs before, inputs after and output), so a
// port of one module can be checked against its own traces before the whole engine exists. trace-select.mjs then
// replays each pooled call alone, keeps the calls that together reach the most of the function's branches, and writes
// the traces a port reads.
//
// Which calls are pooled: per function and pair, its calls number 0, 1, 2, 4, 8, 16 ... (so the first calls of a build
// and calls spread over its frames), pooled by reservoir (a fixed seed: the same corpus gives the same pool) up to
// --pool per function. A call is recorded whole: its arguments with js-value.mjs before it and after it, its result
// (or what it threw), the module state it reads (trace-hooks.mjs STATE), and every call it made of a function it was
// given (an argument, or a function field of an argument up to six objects deep): those calls' arguments and results
// in order, so a replay can answer them without the caller (the "calls" list; {"$":"fn","slot":k} marks function k),
// and the result of every call of an exported engine function made while it ran, in order (the "subs" list:
// { fn: "<module>.<name>", out }; math.js's calls are left out, it is the shared math; cut off past MAX_SUBCALLS or
// MAX_SUB_BYTES, then null): a port of the recorded
// function whose callee in another module is not ported yet takes that callee's result from there (cc-motion
// trace.rs answer), so a lane checks its modules without waiting for the others. A sub's result only: a callee that
// changes its arguments in place is answered without those changes.
// Calls of the functions that run the whole build (ORCHESTRATORS) are counted, not recorded: the whole-engine oracle
// checks them. A recorded call over MAX_BYTES is dropped (counted).
import { execFileSync } from "node:child_process";
import { register } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { decode, encode } from "./js-value.mjs";

export const ORCHESTRATORS = new Set(["engine.buildClip", "carry.carriedBuild", "hand-hold.planHolds", "line-memo.keepSteps"]);
const MAX_BYTES = 6e6;
const S = { on: false, paused: 0, pair: -1, frames: 0, pool: 300, fns: new Map(), seed: 12345, depth: 0, active: [] };
const MAX_SUBCALLS = 20000, MAX_SUB_BYTES = 4e6;
const rand = () => { S.seed = (Math.imul(S.seed, 1103515245) + 12345) >>> 0; return S.seed / 4294967296; };

export function install({ engineDir, pool }) {
	S.pool = pool;
	// the export names and kinds of every module, read in a child process (this process must load them wrapped)
	const kinds = JSON.parse(execFileSync(process.execPath, ["--input-type=module", "-e", `
		const { readdirSync } = await import("node:fs"), dir = ${JSON.stringify(engineDir)}, out = {};
		for (const f of readdirSync(dir).filter(f => f.endsWith(".js")).sort()) { const ns = await import(dir + "/" + f); out[f.slice(0, -3)] = Object.fromEntries(Object.entries(ns).map(([k, v]) => [k, typeof v])); }
		console.log(JSON.stringify(out));`], { encoding: "utf8", env: process.env }));
	register("./trace-hooks.mjs", import.meta.url, { data: { engineDir, tracer: import.meta.url, kinds } });
}
export function pairStart(k, frames) { S.on = true; S.pair = k; S.frames = frames; }
export function pairEnd() { S.on = false; }
export function pause(p) { S.paused += p ? 1 : -1; }

const scheduled = i => i < 3 || (i & (i - 1)) === 0;
const balanceOn = () => process.env.LOWVIS_BALANCE_ASSIST === "1";

/** Every wrapped export calls this. */
export function __call(mod, name, R, args) {
	const fn = R[name], key = `${mod}.${name}`;
	let s = S.fns.get(key);
	if (!s) S.fns.set(key, (s = { mod, name, calls: 0, pairs: new Set(), at: -1, n: 0, seen: 0, pool: [], big: 0, orchestrator: ORCHESTRATORS.has(key) }));
	s.calls++;
	if (S.active.length && !S.paused && mod !== "math") return under(s, key, fn, R, args); // math.js is the shared math: never a stub, never answered
	if (!S.on || S.paused || s.orchestrator) return fn(...args);
	return sampled(s, fn, R, args);
}

// a call made while recorded calls run: its result goes to each of them (the "subcalls": what a port of the recorded
// function gets from a function of another module that is not ported yet), and it may be sampled itself
function under(s, key, fn, R, args) {
	const out = S.on && !s.orchestrator ? sampled(s, fn, R, args) : fn(...args);
	S.paused++;
	try {
		for (const r of S.active) {
			if (r.subs.length >= MAX_SUBCALLS || r.subBytes > MAX_SUB_BYTES) { r.subsCut = true; continue; }
			const e = encode({ out }, { known: r.known }), n = JSON.stringify(e).length;
			r.subBytes += n; r.subs.push({ fn: key, out: e.out });
		}
	} finally { S.paused--; }
	return out;
}

function sampled(s, fn, R, args) {
	if (s.at !== S.pair) { s.at = S.pair; s.n = 0; s.pairs.add(S.pair); }
	if (!scheduled(s.n++)) return fn(...args);
	// reservoir: decide before recording, so a call not kept costs nothing
	s.seen++;
	const slot = s.pool.length < S.pool ? s.pool.length : Math.floor(rand() * s.seen);
	if (slot >= S.pool) return fn(...args);
	return record(s, slot, fn, R, args);
}

function record(s, slot, fn, R, args) {
	const fns = [], calls = [], patched = [];
	const slotOf = f => { let k = fns.indexOf(f); if (k < 0) { k = fns.length; fns.push(f); calls.push([]); } return k; };
	const known = new Map(); // the objects of the call's inputs -> their path: a given function's result that is one of them is written as that path
	const recorder = (f, k) => function (...a) {
		// what a given function calls is not the recorded call's own: a replay answers the given function whole
		const was = S.active; S.active = [];
		let r;
		try { r = f.apply(this, a); } finally { S.active = was; }
		S.paused++; try { calls[k].push(calls[k].length < 4000 ? encode({ args: a, out: r }, { known }) : null); } finally { S.paused--; }
		return r;
	};
	// the functions it is given: arguments, and function fields of objects among them up to six deep
	const live = args.slice();
	live.forEach((a, i) => { if (typeof a === "function") live[i] = recorder(a, slotOf(a)); });
	const walk = (o, depth, seen) => {
		if (!o || typeof o !== "object" || depth > 6 || seen.has(o) || ArrayBuffer.isView(o) || o instanceof Map || o instanceof Set) return;
		seen.add(o);
		if (Array.isArray(o)) { if (o.length <= 64) o.forEach(x => walk(x, depth + 1, seen)); return; }
		for (const k of Object.keys(o)) {
			const v = o[k];
			if (typeof v === "function") { const d = Object.getOwnPropertyDescriptor(o, k); if (d.writable && d.configurable) patched.push([o, k, v]); }
			else walk(v, depth + 1, seen);
		}
	};
	const seen = new Set(); args.forEach(a => walk(a, 0, seen));
	patched.forEach(([, , v]) => slotOf(v));
	const fnOpt = f => { const k = fns.indexOf(f); return k >= 0 ? { slot: k } : {}; };
	S.paused++;
	let before; // one root for what goes in: { args, state? } (refs name paths from it: "/args/0/...")
	try { before = encode(R.__state ? { args, state: R.__state.get() } : { args }, { fn: fnOpt, paths: known }); } finally { S.paused--; }
	const recs = patched.map(([o, k, v]) => (o[k] = recorder(v, fns.indexOf(v))));
	const rec = { known, subs: [], subBytes: 0, subsCut: false };
	let out, threw = null;
	S.active.push(rec);
	try { out = fn(...live); } catch (e) { threw = e; } finally { S.active.pop(); }
	S.paused++;
	try {
		patched.forEach(([o, k, v], i) => { if (o[k] === recs[i]) o[k] = v; });
		const after = encode({ args, out: threw ? undefined : out }, { fn: fnOpt });
		let sample = null;
		try { sample = slim(s, fn, R, { pair: S.pair, frames: S.frames, balance: balanceOn(), in: before, threw: threw ? { message: String(threw?.message ?? threw), name: threw?.constructor?.name ?? typeof threw } : null, out: after.out, after, calls, subs: rec.subsCut ? null : rec.subs }); } catch (e) { s.slimError = (s.slimError ?? 0) + 1; if (process.env.TRACE_DEBUG && s.slimError === 1) console.error(`slim ${s.mod}.${s.name}: ${e.stack}`); }
		if (sample) { const text = JSON.stringify(sample); if (text.length > MAX_BYTES) s.big++; else s.pool[slot] = text; }
	} finally { S.paused--; }
	if (threw) throw threw;
	return out;
}

// ---- slimming: replay the recorded call alone on a decoded copy of its inputs, watching which parts it reads and
// writes; keep only those. The slim sample is replayed once more, from its kept parts alone, and kept only when that
// replay gives the recorded output and writes: so every trace stands alone (what the port is checked with).
export const SKIP = Symbol("skip");
const leaf = v => v === null || typeof v !== "object" || ArrayBuffer.isView(v) || v instanceof Map || v instanceof Set;
// a recorded function: answers its recorded calls in order; a result that is a part of the inputs is that part (refIn)
export const answers = (calls, refIn) => node => {
	let i = 0; const list = calls[node.slot];
	if (!list) return () => { throw new Error("trace: a function the call was given was not recorded"); };
	return () => { if (i >= list.length || !list[i]) throw new Error("trace: more calls of a given function than recorded"); return decode(list[i++], { symbols: SYMBOLS, refIn }).out; };
};
const refsIn = calls => { const out = new Set(); JSON.stringify(calls, (k, v) => { if (v && v.$ === "ref" && v.in !== undefined) out.add(v.in); return v; }); return out; };
export const SYMBOLS = {};
export function setSymbols(map) { Object.assign(SYMBOLS, map); }

function watched(root, pathOf) {
	const reads = new Set(), writes = new Set(), proxies = new WeakMap(), raws = new WeakMap(); let on = true;
	const name = k => (typeof k === "symbol" ? `@@${k.description ?? ""}` : String(k));
	const wrap = (v, path) => {
		if (leaf(v)) return v;
		if (proxies.has(v)) return proxies.get(v);
		const base = pathOf.get(v) ?? path;
		const p = new Proxy(v, {
			get(t, k) {
				const x = Reflect.get(t, k);
				if (!on || (typeof k === "symbol" && !Object.values(SYMBOLS).includes(k))) return typeof x === "function" && typeof k === "symbol" ? x : x;
				if (typeof x === "function" && !Object.hasOwn(t, k)) return x; // a method of Array.prototype and the like
				reads.add(`${base}/${name(k)}`);
				return wrap(x, `${base}/${name(k)}`);
			},
			has(t, k) { if (on) reads.add(`${base}/${name(k)}`); return Reflect.has(t, k); },
			ownKeys(t) { if (on) reads.add(`${base}/*`); return Reflect.ownKeys(t); },
			getOwnPropertyDescriptor(t, k) { if (on) reads.add(`${base}/${name(k)}`); const d = Reflect.getOwnPropertyDescriptor(t, k); return d; },
			set(t, k, x) { if (on) writes.add(`${base}/${name(k)}`); t[k] = raws.get(x) ?? x; return true; },
			deleteProperty(t, k) { if (on) writes.add(`${base}/${name(k)}`); return Reflect.deleteProperty(t, k); },
			defineProperty(t, k, d) { if (on) writes.add(`${base}/${name(k)}`); return Reflect.defineProperty(t, k, d); },
		});
		proxies.set(v, p); raws.set(p, v);
		return p;
	};
	return { root: wrap(root, ""), reads, writes, stop: () => { on = false; }, raw: x => raws.get(x) ?? x, wrap: (x, p) => { if (on) reads.add(p); return on ? wrap(x, p) : x; } };
}

/** The node of an encoded tree at a path ("" the root; "/a/0/b"); SKIP when the path leads nowhere. */
export function nodeAt(tree, path) {
	if (path === "") return tree;
	let v = tree;
	for (const k of path.slice(1).split("/")) {
		if (v === null || typeof v !== "object") return SKIP;
		if (v.$ === "map" || v.$ === "set") return SKIP;
		v = Array.isArray(v) ? v[Number(k)] : v[k];
		if (v === undefined) return SKIP;
	}
	return v;
}
/** An encoded tree cut to the read paths: an object or array keeps the read keys (an object whose keys were listed,
 *  "/*", keeps all its keys, an unread one's value as an empty skeleton), a read node with nothing read below it is kept
 *  whole, an unread array item becomes null; the targets of refs met in what is kept are kept whole (wholes: so too). */
function prune(tree, reads, wholes = new Set()) {
	const keep = new Set([""]), listed = new Set();
	const add = p => { for (let q = p; q; q = q.slice(0, q.lastIndexOf("/"))) keep.add(q); };
	for (const p of wholes) add(p);
	for (const r of reads) { if (r.endsWith("/*")) { const o = r.slice(0, -2); add(o); listed.add(o); } else add(r); }
	const skeleton = v => (v === null || typeof v !== "object" ? v : Array.isArray(v) ? [] : v.$ ? v : {});
	const refsOf = node => { JSON.stringify(node, (k, v) => { if (v && v.$ === "ref" && typeof v.to === "string" && !wholes.has(v.to)) { wholes.add(v.to); add(v.to); } return v; }); return node; };
	const below = path => { for (const q of keep) if (q.startsWith(`${path}/`)) return true; return false; };
	const full = (node, path) => {
		if (node === null || typeof node !== "object") return node;
		if (wholes.has(path) || (!Array.isArray(node) && node.$ !== undefined) || (reads.has(path) && !below(path))) return refsOf(node);
		if (Array.isArray(node)) return node.map((v, i) => (keep.has(`${path}/${i}`) ? full(v, `${path}/${i}`) : null));
		const o = {};
		for (const [k, v] of Object.entries(node)) { const p = `${path}/${k}`; if (keep.has(p)) o[k] = full(v, p); else if (listed.has(path)) o[k] = skeleton(v); }
		return o;
	};
	let result, size = -1;
	for (let n = 0; n < 12 && keep.size + wholes.size !== size; n++) { size = keep.size + wholes.size; result = full(tree, ""); }
	return result;
}

function slim(s, fn, R, rec) {
	const strip = j => String(JSON.stringify(j, (k, v) => (v && v.$ === "fn" ? { $: "fn" } : v)));
	let w = null;
	const pathOf = new Map(), decoded = decode(rec.in, { symbols: SYMBOLS, fn: answers(rec.calls, p => w.wrap(pathOf.get(p), p)), at: pathOf });
	const objPath = new WeakMap(); for (const [p, o] of pathOf) if (o && typeof o === "object") objPath.set(o, p);
	w = watched(decoded, objPath);
	const live = R.__state ? R.__state.get() : null, liveCopy = live ? { ...live } : null;
	let out, threw = null;
	try {
		if (R.__state) R.__state.set(w.root.state);
		try { out = fn(...w.root.args); } catch (e) { threw = e; }
	} finally { w.stop(); if (R.__state) R.__state.set(liveCopy); }
	// the replay must give what the live call gave
	const got = encode({ args: decoded.args, out: threw ? undefined : out }, { fn: () => ({}), unwrap: w.raw });
	const fail = (what, extra) => {
		s[what] = (s[what] ?? 0) + 1;
		if (process.env.TRACE_DEBUG && s[what] === 1) { console.error(`${what} ${s.mod}.${s.name}: ${extra()}`); if (process.env.TRACE_DUMP) writeFileSync(join(process.env.TRACE_DUMP, `${s.mod}.${s.name}.${what}.json`), JSON.stringify(rec)); }
		return null;
	};
	if (!!threw !== !!rec.threw || (threw && String(threw?.message ?? threw) !== rec.threw.message) || strip(got.out) !== strip(rec.after.out))
		return fail("unreplayed", () => `threw ${threw?.stack?.split("\n").slice(0, 3).join(" | ") ?? null} / recorded ${rec.threw?.message ?? null}\n got ${strip(got.out).slice(0, 300)}\n want ${strip(rec.after.out).slice(0, 300)}`);
	// writes: the paths set or deleted, and the read typed arrays, maps and sets whose values changed
	const writes = new Set([...w.writes].filter(p => p.startsWith("/args/")));
	for (const r of w.reads) if (r.startsWith("/args/")) { const a = nodeAt(rec.in, r), b = nodeAt(rec.after, r); if (a !== SKIP && b !== SKIP && a && typeof a === "object" && !Array.isArray(a) && a.$ && strip(a) !== strip(b)) writes.add(r); }
	const writeList = [...writes].sort().map(p => ({ path: p, value: nodeAt(rec.after, p) })).map(x => (x.value === SKIP ? { path: x.path, deleted: true } : x));
	const badWrite = g => writeList.find(x => { const v = nodeAt(g, x.path); return (v === SKIP) !== !!x.deleted || (!x.deleted && strip(v) !== strip(x.value)); });
	const bw = badWrite(got); if (bw) return fail("unreplayed", () => `write ${bw.path}: got ${strip(nodeAt(got, bw.path)).slice(0, 200)} want ${strip(bw.value).slice(0, 200)}`);
	const reads = new Set([...w.reads, ...refsIn(rec.calls), ...refsIn(rec.subs ?? [])].filter(p => p !== "/args" && p !== "/state"));
	// a part of the inputs that the result or a write holds (a ref to it) is compared whole: keep it whole
	const held = new Set(); JSON.stringify([rec.after.out, writeList], (k, v) => { if (v && v.$ === "ref" && typeof v.to === "string" && v.to.startsWith("/args/")) held.add(v.to); return v; });
	const slimIn = prune(rec.in, reads, held);
	// the slim sample alone must give the same again
	const at2 = new Map(), again = decode(slimIn, { symbols: SYMBOLS, fn: answers(rec.calls, p => at2.get(p)), at: at2 });
	let out2, threw2 = null;
	try { if (R.__state) R.__state.set(again.state); try { out2 = fn(...again.args); } catch (e) { threw2 = e; } } finally { if (R.__state) R.__state.set(liveCopy); }
	const got2 = encode({ args: again.args, out: threw2 ? undefined : out2 }, { fn: () => ({}) });
	if (!!threw2 !== !!rec.threw || strip(got2.out) !== strip(rec.after.out)) return fail("unslim", () => `threw ${threw2?.stack?.split("\n").slice(0, 3).join(" | ") ?? null}\n got ${strip(got2.out).slice(0, 300)}\n want ${strip(rec.after.out).slice(0, 300)}`);
	const bw2 = badWrite(got2); if (bw2) return fail("unslim", () => `write ${bw2.path}`);
	return { pair: rec.pair, frames: rec.frames, balance: rec.balance, in: slimIn, ...(rec.threw ? { threw: rec.threw } : { out: rec.after.out }), writes: writeList, calls: rec.calls.map(list => list.filter(Boolean)), subs: rec.subs, reads: [...reads].sort() };
}

/** Writes <dir>/pool/<module>.<function>.jsonl (one recorded call a line) and <dir>/pool/summary.json. */
export function finish(dir) {
	mkdirSync(join(dir, "pool"), { recursive: true });
	const summary = [];
	for (const [key, s] of [...S.fns].sort((a, b) => (a[0] < b[0] ? -1 : 1))) {
		const pool = s.pool.filter(Boolean);
		if (pool.length) writeFileSync(join(dir, "pool", `${key}.jsonl`), pool.join("\n") + "\n");
		summary.push({ fn: key, calls: s.calls, pairs: s.pairs.size, candidates: s.seen, pooled: pool.length, tooBig: s.big, unreplayed: s.unreplayed ?? 0, unslim: s.unslim ?? 0, slimError: s.slimError ?? 0, orchestrator: s.orchestrator });
	}
	writeFileSync(join(dir, "pool", "summary.json"), JSON.stringify(summary, null, 1));
}
