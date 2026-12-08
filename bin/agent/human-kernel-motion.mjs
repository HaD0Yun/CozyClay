// The motion asks of a human project on the native scene kernel (CONTRACT-HUMAN.md 4): each ask an eval left waiting
// is made by the motion writer and the lowvis engine that exist today (motion-run.mjs runMotion, unchanged in what it
// does), with the page's describe answered from the kernel's document and the install's editor actions answered on a
// copy of it (human-kernel-install.mjs); the result goes back as the ask's answer (`fulfil`), whose ops and new state
// the kernel writes in one transaction and whose observation tells the installed bodies' facts. The writer's model,
// prompt, manual and told facts are the base's: only where the scene is read from and where the install lands differ.
// The note the writer gets is the ask's words and two sentences this file makes from the document, with no word of
// its own on any motion (root rules 1, 2): how long the clip is, and which id of the scene each person's script name is.
// One sentence of the base's request is left out: what the Studio agent does after the writer (afterNote), which this
// path does not do.
// What the agent is told of a motion is what the Studio agent's motion tool tells on the page path of a plain turn
// (motion-door.mjs: the answer of motion_result, and the facts of the writer's last compile, motion-facts.mjs), less
// what the kernel's own head line and report already say: the answer is built by that tool's own code over this run,
// the install's contacts and gaps measured as the page measures them (motion-fit.mjs installFit, the page's
// contact_gaps answered on the meshes the Studio builds: human-kernel-install.mjs contactGaps), and handed to the
// kernel as the result's `told`, which its fulfil answer tells line by line (CONTRACT-HUMAN.md 13). No fact is made
// here: each is a field the page path computes, and `people` binds the ids those fields name people by to the script's
// names this path's agent knows (peopleOf).
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { kernelEditor } from "./human-kernel-install.mjs";
import { createMotionDoor } from "./motion-door.mjs";
import { factsAnswer, factsOf } from "./motion-facts.mjs";
import { installFit } from "./motion-fit.mjs";
import { motionOff } from "./motion-engine.mjs";
import { requestOf } from "./motion-request.mjs";
import { runMotion } from "./motion-run.mjs";
import { hasMissingLine } from "../../src/lowvis/pi/placed.mjs";

// The motion engine of this path (COZYCLAY_KERNEL_MOTION=1, the kernel arm's switch; off, the page's JS engine as
// before): every build of a motion asked of this process after this file is loaded (the writer's compile tool,
// src/lowvis/pi/offender.mjs compile, and any other module that imports src/lowvis/engine-simple/engine.js from then on)
// is made by the kernel's own motion engine, crate cc-motion in the kernel's WASM module (src/kernel/cc-kernel.wasm,
// `motion` of CONTRACT.md's sessionless methods), in this process and as synchronously as the JS engine's buildClip.
// The clip and the report it gives are those buildClip gives (native/kernel/PORT-MOTION.md: the same within 1e-5), and
// everything that reads them, the writer's told lines, checks and rows, is the JS code it was. A build the kernel's
// engine refuses or fails is built again by the JS engine, so its error is the JS engine's own (its words and the file
// the compile tool names); a module already loaded keeps the engine it has. The page is not touched.
export const kernelMotionOn = env => env?.COZYCLAY_KERNEL_MOTION === "1";
const ENGINE = new URL("../../src/lowvis/engine-simple/engine.js", import.meta.url).href, SHIM = "cozyclay-kernel-motion:engine.js";
const KEY = Symbol.for("cozyclay.kernelMotion");
/** The forms of native/kernel/tools/oracle/js-value.mjs the kernel writes (typed arrays, NaN, infinities, -0, undefined) as JS values. */
function fromKernel(v) {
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
/** The kernel's WASM module, instantiated in this process: request -> response (kernel-wasm.js's protocol, made synchronous). */
function kernelModule() {
	const bytes = readFileSync(new URL("../../src/kernel/cc-kernel.wasm", import.meta.url)), encoder = new TextEncoder(), decoder = new TextDecoder();
	const { exports } = new WebAssembly.Instance(new WebAssembly.Module(bytes), {});
	return request => {
		const b = encoder.encode(JSON.stringify(request)), ptr = exports.cc_alloc(b.length);
		new Uint8Array(exports.memory.buffer, ptr, b.length).set(b);
		const out = exports.cc_handle(ptr, b.length);
		exports.cc_free(ptr, b.length);
		const n = new DataView(exports.memory.buffer).getUint32(out, true);
		return JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, out + 4, n)));
	};
}
/**
 * Turns the switch's engine on for this process (once; what kernelMotionOn(env) asks). -> the builds made so far:
 * { kernel: by cc-motion, js: given back to the JS engine (a refusal or failure there, or no scene given) }.
 */
export function useKernelMotion() {
	if (globalThis[KEY]) return globalThis[KEY].count;
	let call = null;
	const count = { kernel: 0, js: 0 };
	globalThis[KEY] = {
		count,
		/** buildClip(written, def, js): the clip of the kernel's engine, or null for the JS engine's own (js: its buildClip). */
		build(written, def) {
			if (!def) return null;
			try {
				call ??= kernelModule();
				const r = call({ method: "motion", params: { scene: def, spec: written, balance: globalThis.process?.env?.LOWVIS_BALANCE_ASSIST === "1" } });
				if (!r?.ok || r.result?.thrown) return null;
				if (!count.kernel) console.log("[kernel-motion] motions are built by the kernel's motion engine cc-motion (COZYCLAY_KERNEL_MOTION=1)");
				count.kernel++;
				return fromKernel(r.result);
			} catch {
				call = null; // a module that trapped is made again for the next build
				return null;
			}
		},
	};
	const source = `import * as js from ${JSON.stringify(ENGINE)};\nexport * from ${JSON.stringify(ENGINE)};\nconst k = globalThis[Symbol.for("cozyclay.kernelMotion")];\nexport function buildClip(written, def) { const built = k.build(written, def); if (built) return built; k.count.js++; return def === undefined ? js.buildClip(written) : js.buildClip(written, def); }\n`;
	registerHooks({
		resolve(specifier, context, next) {
			if (specifier === SHIM) return { url: SHIM, shortCircuit: true };
			const r = next(specifier, context);
			return r.url === ENGINE && context.parentURL !== SHIM ? { ...r, url: SHIM, shortCircuit: true } : r; // the shim itself reaches the JS engine
		},
		load(url, context, next) {
			return url === SHIM ? { format: "module", source, shortCircuit: true } : next(url, context);
		},
	});
	return count;
}
if (kernelMotionOn(globalThis.process?.env)) useKernelMotion();

const FPS = 24;
const activeScene = doc => { const all = doc?.scenes?.scenes ?? []; return all.find(s => s.id === doc?.scenes?.activeSceneId) ?? all[0] ?? null; };
/** The fixed sentence a motion's note carries on the clip's length (CONTRACT-HUMAN.md 4.3). */
export const framesSentence = frames => `The clip is ${frames} frames long (${Math.round((frames / FPS) * 10) / 10} s at ${FPS} fps).`;
/** The fixed sentence that joins the script's names of people to the ids the writer's scene lists them under. */
export const namesSentence = pairs => (pairs.length ? `The people this note names, by their ids in the Studio scene below: ${pairs.map(([name, id]) => `${name} = ${id}`).join(", ")}.` : null);
/**
 * The note the writer gets for an ask: its words; the clip's length, the ask's own frames or, when it names none, the
 * timeline's (`timeline`: an ask without frames is for the whole clip, CONTRACT-HUMAN.md 3.4); and `names`
 * ([[script name, writer's id]]) when the script's names of the people are not the ids the writer is told.
 */
export const noteOf = (ask, { timeline = null, names = [] } = {}) => {
	const frames = Number.isInteger(ask.frames) ? ask.frames : Number.isInteger(timeline) ? timeline : null;
	return [ask.words, frames === null ? null : framesSentence(frames), namesSentence(names)].filter(Boolean).join("\n");
};

/**
 * [[script name, writer's id]] of the people the writer is told, where the two differ: the script binds a name to a
 * cast row (the kernel block's names), and the writer's scene lists that row under the id studioScene gives it
 * (src/lowvis/studio/scene.js: the row's id made a word, or the id an installed take's writer gave it).
 */
function peopleNames(document, read, studioScene, env) {
	const off = motionOff(env), bound = new Map((activeScene(document)?.stage?.kernel?.names ?? []).filter(n => n?.kind === "person" && typeof n.id === "string").map(n => [n.id, n.name]));
	if (!bound.size) return [];
	const told = studioScene(read, { turn: !off.includes("turn"), body: !off.includes("body"), kinds: !off.includes("kinds") }).ids.characters;
	return Object.entries(told).map(([writerId, rowId]) => [bound.get(rowId), writerId]).filter(([name, writerId]) => name && name !== writerId);
}

/**
 * What the base's request says, when it carries a note, of the Studio agent's work after the writer: that it gives the
 * writer's props a look and adds the rest of the set (motion-request.mjs). On this path the set, its looks and the
 * camera are made by the eval before the motion, and a prop the writer adds stays the plain solid it is, so the
 * sentence is not true here and the writer is not told it. -> { before, after }: the request's sentences before it and
 * the sentence itself, found as what requestOf adds for a note, so they follow the base's own wording; null when the
 * base adds nothing for a note.
 */
export function afterNote(env = process.env) {
	const off = motionOff(env), flags = [!off.includes("body"), !off.includes("kinds")], none = { characters: [], props: [] };
	const before = requestOf({ note: null }, 0, none, null, ...flags), noted = requestOf({ note: "." }, 0, none, null, ...flags), at = noted.lastIndexOf(before);
	const after = at < 0 ? "" : noted.slice(at + before.length);
	return after.trim() ? { before, after } : null;
}
/** runMotion's deps with the writer's request less that sentence. deps: the caller's (tests), else the ones runMotion loads itself (motion-run.mjs realDeps). */
export async function writerDeps(deps, env = process.env) {
	const own = deps ?? await Promise.all([import("../../src/lowvis/pi/harness.mjs"), import("../../src/lowvis/studio/install.js"), import("../../src/lowvis/studio/scene.js"), import("../../src/lowvis/studio/attach.js"), import("../../src/lowvis/pi/shapes.mjs")])
		.then(([{ runScene }, { installClip, addStandIn, standInOf, placeSetLater }, { studioScene }, { eulerXYZ }, { sceneShapes }]) => ({ runScene, installClip, addStandIn, standInOf, studioScene, placeSetLater, eulerXYZ, sceneShapes, readClip: file => JSON.parse(readFileSync(file, "utf8")) }));
	const cut = afterNote(env);
	return cut ? { ...own, runScene: args => own.runScene({ ...args, request: typeof args?.request === "string" ? args.request.replace(cut.before + cut.after, cut.before) : args?.request }) } : own;
}

/** What the kernel keeps of runMotion's answer (`fulfil` result, CONTRACT-HUMAN.md 4.5). The report ends with its
 *  Missing line (motion-run.mjs reportOf writes it there; added here where a report has none), and `missing` is not
 *  given beside it: the kernel's answer tells the report and then `missing`, which told the same words twice. */
function resultOf(done) {
	const keep = ["name", "report", "frames", "clipSeconds", "tookSeconds", "compiles", "characterIds", "objectIds", "used", "writer"];
	const out = Object.fromEntries(keep.filter(k => done[k] !== undefined && done[k] !== null).map(k => [k, done[k]]));
	const missing = typeof done.missing === "string" && done.missing.trim() ? done.missing.trim() : null;
	if (missing && !hasMissingLine(out.report)) out.report = [typeof out.report === "string" && out.report.trim() ? out.report : null, `Missing: ${missing}`].filter(Boolean).join("\n");
	return out;
}

/** The fields of the page's motion answer the kernel's fulfil answer says in its own words: its head line (installed or
 *  not and why; of an installed motion the frames and the people), the report with its Missing line; and what is no
 *  fact of this path: ok, and undo (the page's receipt ids; here one `tx undo` takes the motion back). */
export const KERNEL_SAYS = new Set(["ok", "report", "missing", "installed", "notInstalled", "undo"]), KERNEL_SAYS_INSTALLED = new Set(["frames", "characters"]);
/** The page's answer (motion-door.mjs motion_result, with facts) less what the kernel says: the result's `told`, or null when nothing is left. */
export function toldOf(answer) {
	const says = key => KERNEL_SAYS.has(key) || (answer?.installed === true && KERNEL_SAYS_INSTALLED.has(key));
	const told = Object.fromEntries(Object.entries(answer ?? {}).filter(([key, value]) => !says(key) && value !== undefined && value !== null));
	return Object.keys(told).length ? told : null;
}

/** Which script name each person the writer animated is, by the ids the told fields name them with: { <script name>:
 *  "<writer's id> (<Studio id>)" }, the form factsOf names a body in (motion-facts.mjs). The page's agent knows the
 *  Studio ids; this path's agent knows the script's names (the kernel block's names), and the kernel's own lines use
 *  those. ids: the writer's ids of the characters ({ <writer's id>: <Studio id> }, studioScene ids.characters). */
export function peopleOf(document, ids) {
	const bound = new Map((activeScene(document)?.stage?.kernel?.names ?? []).filter(n => n?.kind === "person" && typeof n.id === "string").map(n => [n.id, n.name]));
	const out = Object.fromEntries(Object.entries(ids ?? {}).filter(([, studioId]) => bound.has(studioId)).map(([writerId, studioId]) => [bound.get(studioId), `${writerId} (${studioId})`]));
	return Object.keys(out).length ? out : null;
}

const reason = error => `${error?.code ? `${error.code}: ` : ""}${error?.message ?? "the motion was not made"}`;

/**
 * fulfilAsks({ kernel, session, words, figure, env, writer?, memoryKey?, signal?, deps?, onRun?, onAnswer? })
 *   -> [{ ask, answer (the kernel's fulfil observation) }]
 * Runs every ask the session holds as "asked", oldest first, one after another (a later ask's writer reads the scene
 * the earlier install left). words: the user's message of the turn, as typed (the writer quotes it). figure: the look
 * name the Studio would answer in describe. writer: the motion writer's route (motion-writer.mjs writerRoute), or null
 * for the environment's (motion-engine.mjs motionWriter). deps: runMotion's (tests: a hand-written spec in place of the
 * writer). onRun({ ask, ms, installed, name }) after each run; onAnswer({ ask, answer }) after each fulfil.
 * An ask whose motion could not be made is answered not installed with the reason (the writer's notInstalled, the
 * error it ended on, or the install action that was refused); a stop on request (code "aborted") is thrown and leaves
 * the ask waiting. Anything else that throws (the kernel, the Studio's record modules) is thrown with `answered`: the
 * asks answered before it; the others still wait.
 */
export async function fulfilAsks({ kernel, session, words, figure, env = process.env, writer = null, memoryKey = null, signal = null, deps = null, onRun = () => {}, onAnswer = () => {} }) {
	const { asks } = await kernel.call("asks", session, { status: "asked" });
	const answered = [];
	try {
		const told = asks.length ? await writerDeps(deps, env) : null;
		for (const ask of asks) {
			const t0 = Date.now(), { document } = await kernel.call("doc", session, {}), built0 = { ...(globalThis[KEY]?.count ?? {}) };
			const editor = await kernelEditor({ document, ask, figure });
			const hub = { command: async (name, args) => {
				if (name === "describe") return editor.describe(args);
				if (name === "contact_gaps") return editor.contactGaps(args);
				throw Object.assign(new Error(`${name} is not answered from the kernel's document`), { code: "UNSUPPORTED" });
			} };
			// the install action the editor refused, if any: the reason an install that stopped is answered with
			let refusal = null;
			const invoke = async (action, args) => { try { return await editor.invoke(action, args); } catch (error) { refusal = { action, error }; throw error; } };
			const note = noteOf(ask, { timeline: activeScene(document)?.shotDocument?.frameCount ?? 360, names: peopleNames(document, editor.describe({}), told.studioScene, env) });
			let done = null, failed = null, page = null;
			// the facts of the writer's last compile, as a plain turn's draft reads them (motion-draft.mjs onCompiled: the
			// compile's clip, its spec, the rows its tool told, the Studio ids of the writer's characters)
			const key = memoryKey ?? session, seen = { ids: {}, facts: null };
			const runScene = args => told.runScene({ ...args, onCompiled: compiled => {
				try { args?.onCompiled?.(compiled); } catch { /* as the harness: a failing listener never fails the run */ }
				if (compiled?.placed) return;
				try { seen.facts = { n: compiled.n, facts: factsOf({ clip: told.readClip(compiled.clip), spec: structuredClone(compiled.spec ?? null), told: compiled.told ?? [], ids: seen.ids }) }; } catch { /* no facts of it */ }
			} });
			// the page's motion tool over this run: its answer is answerOf(done), with the install's contacts and gaps (installFit)
			const door = createMotionDoor({
				run: async ({ onCompile, onBodies }) => {
					done = await runMotion({ words, note, memoryKey: key, hub, workspaceHandle: null, invoke, signal, env, writer, deps: { ...told, runScene }, onCompile, onBodies, onScene: ids => { seen.ids = ids?.characters ?? {}; } });
					return done.installed ? { ...done, ...await installFit(key, hub) } : done;
				},
				mark: async () => null, rollback: async () => null, background: false,
			});
			try {
				const answer = await door.handler({ request: note || ask.words || "." }, { signal });
				page = toldOf({ ...answer, ...factsAnswer({ facts: seen.facts }, done) });
				// first, which script name each person the told fields name by its ids is (peopleOf)
				const people = page ? peopleOf(document, seen.ids) : null;
				if (people) page = { people, ...page };
			} catch (error) {
				if (error?.code === "aborted") throw error;
				failed = error;
			}
			// builds: this ask's motion builds by the kernel's engine and by the JS engine, with the switch on (useKernelMotion)
			const built = globalThis[KEY]?.count, builds = built ? { kernel: built.kernel - (built0.kernel ?? 0), js: built.js - (built0.js ?? 0) } : null;
			if (builds) console.log(`[kernel-motion] ${ask.id}: ${builds.kernel} builds by cc-motion, ${builds.js} by the JS engine`);
			try { onRun({ ask, ms: Date.now() - t0, installed: Boolean(done?.installed), name: done?.name ?? null, error: failed ? String(failed.message ?? failed) : null, ...(builds ? { builds } : {}) }); } catch { /* a failing view never fails the run */ }
			// a motion made whose install an editor action refused: said with that action and its reason. runMotion's own
			// sentence for it names the Studio and a later call that installs the kept motion, neither of which this path has.
			const why = done?.notInstalled ?? (failed?.code === "studio" && refusal ? `the motion was made, but its install was refused at ${refusal.action}: ${reason(refusal.error)}` : reason(failed));
			const result = done?.installed
				? { ...resultOf(done), installed: true, ...(page ? { told: page } : {}) }
				: { ...(done ? resultOf(done) : {}), installed: false, notInstalled: why, ...(page && done ? { told: page } : {}) };
			let answer;
			try { answer = await kernel.call("fulfil", session, { ask: ask.id, ...(done?.installed ? { ops: editor.ops() } : {}), result }); }
			catch (error) {
				// the kernel refused the install's records: the ask stays waiting, so it is answered not installed with the kernel's reason
				if (!done?.installed) throw error;
				answer = await kernel.call("fulfil", session, { ask: ask.id, result: { ...resultOf(done), installed: false, notInstalled: `the motion was made (${done.name}), but the kernel refused its records: ${reason(error)}` } });
			}
			try { onAnswer({ ask, answer }); } catch { /* advisory */ }
			answered.push({ ask, answer });
		}
	} catch (error) {
		throw Object.assign(error instanceof Error ? error : new Error(String(error)), { answered });
	}
	return answered;
}
