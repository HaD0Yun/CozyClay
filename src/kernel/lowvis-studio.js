// A lowvis clip in the Studio, answered by the kernel: the viewport module's `lowvis.*` studio methods (crate
// cc-viewport lowvis_studio.rs over cc-told's ports of src/lowvis/studio/*), one synchronous JSON call each. Values cross
// in the kernel's tagged JSON (typed arrays, Map, Set, undefined, NaN, infinities, -0), so an answer has the shape the
// JS answered. The module is loaded when this file is first imported (Node reads it from disk); a page or a process
// where it does not load gets that reason thrown by every call, never a JS answer in its place.
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	reason = `the kernel's lowvis studio reads did not load: ${error?.message ?? error}`;
}

const TYPED = [[Float32Array, "f32"], [Float64Array, "f64"], [Uint8ClampedArray, "u8c"], [Uint8Array, "u8"], [Int8Array, "i8"], [Uint16Array, "u16"], [Int16Array, "i16"], [Uint32Array, "u32"], [Int32Array, "i32"]];
const KINDS = Object.fromEntries(TYPED.map(([type, tag]) => [tag, type]));

/** A number as the kernel's JSON carries it. */
const numberTo = n => (Number.isNaN(n) ? { $: "nan" } : n === Infinity ? { $: "inf" } : n === -Infinity ? { $: "-inf" } : Object.is(n, -0) ? { $: "-0" } : n);

/** A JS value in the kernel's tagged JSON (cc-motion js.rs from_json). */
export function toKernel(v) {
	if (v === undefined) return { $: "undef" };
	if (typeof v === "number") return numberTo(v);
	if (v === null || typeof v !== "object") return typeof v === "function" ? { $: "undef" } : v;
	if (ArrayBuffer.isView(v)) {
		const tag = TYPED.find(([type]) => v instanceof type)?.[1] ?? "f64";
		return { $: tag, v: Array.from(v, numberTo) };
	}
	if (Array.isArray(v)) return v.map(toKernel);
	if (v instanceof Map) return { $: "map", v: [...v].map(([k, x]) => [toKernel(k), toKernel(x)]) };
	if (v instanceof Set) return { $: "set", v: [...v].map(toKernel) };
	const out = {};
	for (const [k, x] of Object.entries(v)) if (x !== undefined && typeof x !== "function") out[k] = toKernel(x);
	return out;
}

/** The kernel's tagged JSON (cc-motion js.rs to_json) as JS values. */
export function fromKernel(v) {
	if (Array.isArray(v)) return v.map(fromKernel);
	if (!v || typeof v !== "object") return v;
	const t = v.$;
	if (typeof t === "string") {
		if (t === "nan") return NaN;
		if (t === "inf") return Infinity;
		if (t === "-inf") return -Infinity;
		if (t === "-0") return -0;
		if (t === "undef") return undefined;
		if (KINDS[t] && Array.isArray(v.v)) return KINDS[t].from(v.v.map(fromKernel));
		if (t === "map" && Array.isArray(v.v)) return new Map(v.v.map(([k, x]) => [fromKernel(k), fromKernel(x)]));
		if (t === "set" && Array.isArray(v.v)) return new Set(v.v.map(fromKernel));
	}
	const out = {};
	for (const [k, x] of Object.entries(v)) { const y = fromKernel(x); if (y !== undefined) out[k] = y; }
	return out;
}

/** One `lowvis.*` studio method: params in, the answer as JS values. */
export function studio(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's lowvis studio reads did not load");
	return fromKernel(kernel.view(method, toKernel(params)));
}

/** A JS function of one studio module by name: `call(fn, ...args)` answers what the JS function answered. */
export const moduleOf = method => (fn, ...args) => studio(method, { fn, args });

/**
 * An install the kernel makes with the host's editor actions (`lowvis.install`, `lowvis.addStandIn`): the kernel names
 * each next action, `run(action, args)` runs it (it may be async; a falsy answer is a refused step) and its receipt goes
 * back, until the kernel answers its result.
 */
export async function drive(method, params, run) {
	const answers = [];
	for (;;) {
		const answer = studio(method, { ...params, answers });
		if (!answer || !("step" in answer)) return answer?.done ?? null;
		const receipt = await run(answer.step.action, answer.step.args);
		answers.push(receipt === undefined ? null : receipt);
	}
}
