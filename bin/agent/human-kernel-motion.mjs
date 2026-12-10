// The motion asks of a human project on the native scene kernel (CONTRACT-HUMAN.md 4): each ask an eval left waiting
// is answered by the kernel itself (`answer`, native/kernel/crates/cc-kernel/src/told.rs: crate cc-told, the port of
// the motion tool's answer text, over crate cc-motion, the motion engine, and the shape maker's meshes). The host keeps
// only what is no kernel's work: the motion writer's model session (src/lowvis/pi/harness.mjs runScene). The kernel
// answers an ask in two steps: it names the arguments the writer runs with (the request, the writer's scene, the kept
// motion), this file runs the session, its tool calls answered by the kernel's motion tool (`compile.call`, one tool per
// session), and hands the session's record back; the kernel then installs the motion, measures it and answers the ask
// with its own `fulfil`. No word a model reads is made here (root rules 1, 2, 4, 7).
import { readFileSync } from "node:fs";

/** The forms of native/kernel/tools/oracle/js-value.mjs the kernel writes (typed arrays, NaN, infinities, -0, undefined) as JS values. */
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
		const typed = { f32: Float32Array, f64: Float64Array, u8: Uint8Array, i8: Int8Array, u16: Uint16Array, i16: Int16Array, u32: Uint32Array, i32: Int32Array, u8c: Uint8ClampedArray }[t];
		if (typed && Array.isArray(v.v)) return typed.from(v.v.map(fromKernel));
		if (t === "map" && Array.isArray(v.v)) return new Map(v.v.map(([k, x]) => [fromKernel(k), fromKernel(x)]));
		if (t === "set" && Array.isArray(v.v)) return new Set(v.v.map(fromKernel));
	}
	const out = {};
	for (const [k, x] of Object.entries(v)) { const y = fromKernel(x); if (y !== undefined) out[k] = y; }
	return out;
}

/**
 * The writer's motion tool answered by the kernel (`compile.*`): what runScene's `compileTool` takes (the kernel
 * arm's and the Studio's motion run, motion-run.mjs, motion-refit.mjs). -> (options) -> a tool with the JS tool's face: call(args),
 * prepare(), setShapes(next) (each a promise), state (as the last answer left it), clipFile, outDir, close().
 */
export const kernelCompileTool = kernel => async options => {
	// the run's files where the JS tool puts them (motion-files.mjs runFiles) unless the caller names them
	const { runFiles } = await import("./motion-files.mjs");
	const at = { outDir: options.outDir ?? runFiles(options.name, { prune: true }).outDir, clipFile: options.clipFile ?? runFiles(options.name).clipFile };
	const open = await kernel.call("compile.open", null, { options: JSON.parse(JSON.stringify({ ...options, ...at })) });
	if (typeof open?.thrown === "string") throw new Error(open.thrown); // the tool refused its options, as the JS tool threw
	let state = fromKernel(open.state);
	const step = async (method, params) => {
		const r = await kernel.call(method, null, { tool: open.tool, ...params });
		if (typeof r?.thrown === "string") throw new Error(r.thrown);
		if (r?.state) state = fromKernel(r.state);
		return r;
	};
	return {
		clipFile: open.clipFile, outDir: open.outDir,
		get state() { return state; },
		call: async args => fromKernel((await step("compile.call", { args: args ?? {} })).answer),
		prepare: async () => { await step("compile.prepare", {}); },
		setShapes: async next => { await step("compile.shapes", { shapes: next ?? null }); },
		close: () => kernel.call("compile.close", null, { tool: open.tool }).catch(() => null),
	};
};

/** The switches of the environment the kernel's answer reads (COZYCLAY_ and LOWVIS_ names; nothing else is sent). */
const switches = env => Object.fromEntries(Object.entries(env ?? {}).filter(([k, v]) => /^(COZYCLAY_|LOWVIS_)/.test(k) && typeof v === "string"));
const readClip = file => JSON.parse(readFileSync(file, "utf8"));

/**
 * The writer's session for one ask: runScene with the arguments the kernel named, its tool the kernel's. writer: the
 * motion writer's route (motion-writer.mjs writerRoute) or null for the environment's model (the kernel names it in
 * args); a sign-in that refuses the model at the first call writes on the route after it, once (as motion-run.mjs).
 * -> the session's record, with `compiled` (the last compile it told, its clip read) and the clips read.
 */
async function runWriter(kernel, args, { writer, env, signal, deps }) {
	const runScene = deps?.runScene ?? (await import("../../src/lowvis/pi/harness.mjs")).runScene;
	const compileTool = deps?.runScene ? undefined : kernelCompileTool(kernel);
	let route = (await writer?.instead?.()) ?? writer;
	const asked = () => (route ? { model: route.model, effort: route.effort, ...(route.piModel ? { writer: { models: route.models, model: route.piModel, provider: route.provider, via: route.via, secrets: route.secrets, ...(route.refused ? { refused: route.refused } : {}) } } : {}) } : {});
	let last = null;
	const write = () => runScene({ ...args, ...asked(), env, signal, ...(compileTool ? { compileTool } : {}), onCompiled: compiled => { if (!compiled?.placed) last = compiled; } });
	let record = await write();
	if (route?.refuse && !record.final && record.infraError?.at === "model call 1") {
		const { modelRefused } = await import("./motion-writer.mjs"), next = (await modelRefused(record.infraError)) ? await route.refuse() : null;
		if (next) { route = next; last = null; record = await write(); }
	}
	const { transcript, design, ...kept } = record ?? {};
	const out = { ...kept, compiled: last ? [{ ...last, clip: typeof last.clip === "string" ? readClip(last.clip) : last.clip }] : [] };
	if (out.final && typeof out.final.clip === "string") out.final = { ...out.final, clip: readClip(out.final.clip) };
	return out;
}

/**
 * fulfilAsks({ kernel, session, words, figure, env, writer?, memoryKey?, signal?, deps?, onRun?, onAnswer? })
 *   -> [{ ask, answer (the kernel's fulfil observation) }]
 * Every ask the session holds as "asked", oldest first, answered by the kernel (`answer`); the writer of each runs here
 * between the kernel's two steps. words: the user's message of the turn, as typed (the writer quotes it). figure: the
 * look name the Studio would answer in describe. writer: the motion writer's route, or null for the environment's.
 * deps: { runScene } in place of the real writer's session (tests). onRun({ ask, ms, installed, name, error, by }) after
 * each ask; onAnswer({ ask, answer }) after each. A stop on request (code "aborted") is thrown and leaves the ask
 * waiting; anything else that stops the asks is thrown with `answered`: the asks answered before it; the others wait.
 */
export async function fulfilAsks({ kernel, session, words, figure, env = process.env, writer = null, memoryKey = null, signal = null, deps = null, onRun = () => {}, onAnswer = () => {} }) {
	const answered = [], base = { words: words ?? null, figure: figure ?? null, env: switches(env), ...(memoryKey ? { memoryKey } : {}) };
	let pending = null, t0 = Date.now();
	try {
		for (;;) {
			const r = await kernel.call("answer", session, { ...base, ...(pending ? { writer: pending } : {}) });
			pending = null;
			for (const row of r.answered ?? []) {
				const ask = fromKernel(row.ask), answer = fromKernel(row.answer);
				console.log(`[kernel-told] ${ask.id}: answered by the kernel (cc-told), ${row.run?.installed ? "installed" : "not installed"}`);
				try { onRun({ ask, ms: Date.now() - t0, installed: Boolean(row.run?.installed), name: row.run?.name ?? null, error: null, by: "kernel" }); } catch { /* a failing view never fails the run */ }
				try { onAnswer({ ask, answer }); } catch { /* advisory */ }
				answered.push({ ask, answer });
				t0 = Date.now();
			}
			if (r.error) throw Object.assign(new Error(r.error.message), { code: r.error.code ?? undefined });
			if (!r.writer) break;
			if (signal?.aborted) throw Object.assign(new Error("The turn was stopped."), { code: "aborted" });
			let result;
			try { result = await runWriter(kernel, fromKernel(r.writer.args), { writer, env, signal, deps }); }
			catch (error) {
				if (error?.code === "aborted" || signal?.aborted) throw Object.assign(error instanceof Error ? error : new Error(String(error)), { code: "aborted" });
				// what the writer's session threw: the kernel answers the ask not installed with it
				result = { error: { message: `${error?.code ? `${error.code}: ` : ""}${error?.message ?? error}` } };
			}
			pending = { ask: r.writer.ask, name: r.writer.name ?? null, result };
		}
	} catch (error) {
		throw Object.assign(error instanceof Error ? error : new Error(String(error)), { answered });
	}
	return answered;
}
