// The motion3 engine's plain-data functions, answered by the kernel: the `motion.v3.*` methods of the kernel module
// (crate cc-kernel motion_v3.rs over cc-motion's v3 port of src/motion3), one synchronous JSON call each. The module is
// loaded when this file is first imported (in the page, a compile worker or Node), so every call answers at once.
// The names and answers are those of the JS modules they replace (docs.js, json-patch.js, auto-spec.js,
// install-verdict.js, hybrid-hint.js, patch-guard.js, delta.js, bones.js, edit-carry.js).
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";

let kernel = null;
let reason = null;
let calls = 0;

try {
	kernel = await loadKernelWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's motion functions did not load: ${error?.message ?? error}`;
}

function v3(name, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's motion functions did not load");
	calls++;
	const response = kernel.call({ method: `motion.v3.${name}`, params });
	if (response?.ok) return response.result;
	// a refusal carries the JS's own words ("MOTION_SPEC_INVALID: ..."): the error is the plain Error the JS threw
	if (response?.error?.code === "INVALID_ARGUMENT" && /^MOTION_SPEC_INVALID: /.test(response.error.message ?? "")) throw new Error(response.error.message);
	return kernelResult(response);
}

/** Whether the motion functions are answered by the kernel, how many calls it answered, and why not. */
export const motionV3KernelState = () => ({ kernel: Boolean(kernel), sign: kernel ? "kernel-motion-v3" : null, reason, calls });

/** The agent-facing words of the motion actions (src/commands/motion3.js): each action's description. */
export const MOTION_ACTION_HELP = Object.freeze(kernel ? v3("help", {}).help : {});

/** JSON Patch on a motion spec (a copy; doc is never changed). notes (optional): the lenient form, its lines pushed onto it. */
export function applyPatch(doc, ops, notes) {
	const answer = v3("applyPatch", { doc: doc ?? null, patch: ops ?? null, ...(notes ? { lenient: true } : {}) });
	if (notes) notes.push(...answer.notes);
	return answer.doc;
}

/** spec -> spec with tempo, names, frames, root [x, z] and look resolved; sk is read for its standing hips height. */
export function autoSpec(spec, sk) {
	const y = sk?.restWorldPos?.[sk.index?.Hips]?.[1];
	const out = v3("autoSpec", { spec: spec ?? null, ...(y !== undefined ? { sk: { index: { Hips: 0 }, restWorldPos: [[0, y]] } } : {}) }).spec;
	// a spec that uses none of it comes back as the same object (callers compare by identity): its text is unchanged then
	return JSON.stringify(out) === JSON.stringify(spec ?? null) ? spec : out;
}

/** What the agent wrote: { keys, values, byChannel } over spec.keys before skills expand. */
export const authoredOf = spec => v3("authoredOf", { spec: spec ?? null });

/** install: "ifClean": does a take with QA qa go on over the installed take's { groups } (on: null when none is on)? */
export const installVerdict = (on, qa) => v3("installVerdict", { on: on ?? null, qa });

/** The hint for a compile in a hybrid project whose take stopped paying, or null. */
export const hybridCapsuleHint = (castStyle, { stuck, qa, polish } = {}) => v3("hybridHint", { castStyle: castStyle ?? null, stuck: stuck ?? null, qa: qa ?? null, polish: polish ?? null }).hint;

/** The PATCH_TOO_BROAD note for a patch, or null. */
export const patchTooBroad = patch => v3("patchTooBroad", { patch: patch ?? null }).note;
/** True when after differs from before only in the channels of one authored key, each by a little. */
export const smallKeyPatch = (before, after) => v3("smallKeyPatch", { before: before ?? null, after: after ?? null }).small;
/** The fill a small one-key patch keeps, or null when the gaps fill again. */
export const keptFill = (before, after) => v3("keptFill", { before: before ?? null, after: after ?? null }).kept;

/** What changed against a base spec's QA: { base, resolved, new, worse, better, keys }. */
export const deltaOf = (baseGroups, groups, baseId) => v3("delta", { baseGroups: baseGroups ?? [], groups: groups ?? [], base: baseId ?? null });

// one answer per skeleton and name (a skeleton is not changed once made: rigs answer a new object when registered again)
const bones = new WeakMap();
/** A bone name as the agent writes it -> { bone (the rig's name or null), hint ("; did you mean ..." or "") }. */
export function resolveBone(sk, name) {
	if (typeof name !== "string" || !name) return { bone: null, hint: "" };
	let memo = bones.get(sk);
	if (!memo) bones.set(sk, (memo = new Map()));
	if (!memo.has(name)) memo.set(name, v3("resolveBone", { sk: { index: sk.index, names: sk.names }, name }));
	return { ...memo.get(name) };
}

/** A take's timing edit carried onto the next take of oldFrames -> newFrames frames: null, or { edit (null: dropped), note }. */
export const carryEdit = (edit, oldFrames, newFrames) => v3("carryEdit", { edit: edit ?? null, oldFrames: oldFrames ?? null, newFrames: newFrames ?? null }).carried;

// The bus commands' reads (src/commands/motion3*.js), each the kernel's port of the JS function named.

/** spec-store.js specIdOf: "spec-" + 12 hex digits of the spec's canonical JSON hash. */
export const specIdOf = spec => v3("specId", { spec: spec ?? null }).id;
/** bricks/fill-src.js isFillKey: a key the fill wrote (src: "fill"). */
export const isFillKey = key => v3("isFillKey", { key: key ?? null }).fill;
/**
 * poses.js expandPoses: keys that name a pose written out on the rig `sk` (a skeleton with index and restWorldPos; its
 * standing Hips and LeftFoot heights are what a pose reads). A refusal throws the JS's "MOTION_SPEC_INVALID: ..." Error.
 */
export function expandPoses(spec, sk) {
	const y = bone => sk?.restWorldPos?.[sk.index?.[bone]]?.[1];
	const hips = y("Hips"), ankle = y("LeftFoot");
	return v3("expandPoses", { spec: spec ?? null, ...(sk ? { sk: { ...(hips !== undefined ? { hips } : {}), ...(ankle !== undefined ? { ankle } : {}) } } : {}) }).spec;
}
/** qa/blocking.js blockingOf: the groups a viewer sees (warnings left out). */
export const blockingOf = groups => v3("blockingOf", { groups: groups ?? [] }).groups;
/** qa/blocking.js blockingCount: how many blocking problems a QA has. */
export const blockingCount = qa => v3("blockingCount", { qa: qa ?? null }).count;
/** qa/blocking.js blockingSay: "<b> blocking, <w> warnings". */
export const blockingSay = qa => v3("blockingSay", { qa: qa ?? null }).say;
/** report.js fitOutput: the answer within budget bytes of JSON (default MOTION_OUTPUT_BUDGET), brief first. */
export const fitOutput = (answer, budget) => v3("fitOutput", { answer, ...(budget === undefined ? {} : { budget }) });
/** qa/blocking.js fitFlagged: fitOutput for an answer whose qa is flagged. */
export const fitFlagged = (answer, budget) => v3("fitFlagged", { answer, ...(budget === undefined ? {} : { budget }) });
/** report.js reportPage: one page of a stored answer's part. */
export const reportPage = (parts, specId, part, from = 0, budget) => v3("reportPage", { parts: parts ?? null, specId: specId ?? null, part, from, ...(budget === undefined ? {} : { budget }) });
/** scene.js motionScene: the compile's scene of the project's objects. */
export const motionScene = (objects = []) => v3("motionScene", { objects });
/** schema/fields.js specRefusalPath: the argument path a spec refusal names. */
export const specRefusalPath = message => v3("specRefusalPath", { message: String(message ?? "") }).path;
/** use-shape.js repairOfUse: { path, shape, example } from a refusal that carries a repair line, else null. */
export const repairOfUse = message => v3("repairOfUse", { message: String(message ?? "") });
/** schema/fields.js DESCRIBE_TOPICS: motion.describe's topics. */
export const DESCRIBE_TOPICS = Object.freeze(kernel ? v3("describeTopics", {}).topics : []);

/**
 * carried.js on each `spec.objects` entry: Map id -> { carried, follow, switch, moves } (isCarried, isFollow, isSwitch,
 * movesRecord), in the entries' order.
 */
export const entryKinds = entries => new Map(Object.entries(v3("entryKinds", { entries: entries ?? {} })));

// ---- the motion compile and the reads that compile (crate cc-kernel motion_compile.rs over cc-motion v3 with its
// real seams): the compile job, a saved take's compile, the rig table, describe, keyObject, the spec store and the
// repair watch. Their state (the stores, the registered rigs) lives in this module instance: one per page thread.

const F32 = ["rot", "hips"], OBJECT_F32 = ["pos", "quat", "lvl"], OBJECT_U8 = ["vis", "hold", "world"];
/** A take answered as JSON (number arrays) with the typed arrays the players read (take.js bakeTake's). */
export function typedTake(take) {
	if (!take || typeof take !== "object") return take;
	const out = { ...take };
	for (const k of F32) if (Array.isArray(out[k])) out[k] = Float32Array.from(out[k]);
	if (out.objects && typeof out.objects === "object") {
		out.objects = Object.fromEntries(Object.entries(out.objects).map(([id, track]) => {
			const t = { ...track };
			for (const k of OBJECT_F32) if (Array.isArray(t[k])) t[k] = Float32Array.from(t[k]);
			for (const k of OBJECT_U8) if (Array.isArray(t[k])) t[k] = Uint8Array.from(t[k]);
			return [id, t];
		}));
	}
	return out;
}
/** A take as plain data for the kernel (typed arrays as number arrays). */
const plainTake = take => JSON.parse(JSON.stringify(take, (k, v) => (ArrayBuffer.isView(v) ? Array.from(v) : v)));

/**
 * compile-job.js runCompileJob in the kernel: { value } (its answer, the take's arrays typed) or { error: { message,
 * code, name } } (a refusal carries code INVALID_ARGUMENT). job.flag adds value.flagged: the QA with each group flagged
 * blocking or warning (qa/blocking.js markBlocking on the compile's frames) and its blocking count.
 */
export function compileJob(job) {
	const answer = v3("compileJob", { job });
	return answer.value?.take ? { value: { ...answer.value, take: typedTake(answer.value.take) } } : answer;
}

/** take-source.js compileTakeSource for a saved source with a spec: the installed take (with frames), or null. */
export function compileTake(source) {
	const take = v3("compileTake", { source: source ?? null });
	return take && typedTake(take);
}

/** rigs/posted.js ensureRig in the kernel's rig table: an adapted rig the compiles here read as model `model`. */
export const ensureRig = (model, rig) => v3("ensureRig", { model, rig }).ok;

/** describe.js describe(topic, name): motion.describe's answer; a refusal throws the JS's Error. */
export const describe = (topic, name) => v3("describe", { ...(topic === undefined ? {} : { topic }), ...(name === undefined ? {} : { name }) });
/** describe.js describeMany(asks). */
export const describeMany = asks => v3("describeMany", { asks });

/**
 * key-edit.js keyObject on the installed take's spec, with the objects its skills add (skills expandUse, lenient, on
 * model's rig at body size `size`): { spec, keyed }. A refusal throws the JS's Error.
 */
export const keyObject = (spec, scene, args, model, size = 1) => v3("keyObject", { spec, scene, args, model, size });

/** lenient.js normalizeCompileArgs: motion.compile args with the other spellings of install and repair turned into the declared ones. */
export const normalizeCompileArgs = args => v3("normalizeCompileArgs", { args: args ?? null }).args;

/**
 * people.js peopleOf(characters, selfId, takeOf): scene.people of a compile of character selfId (each other shown
 * character's installed take v3, sampled at its place and size). bodyScale(character) is figure.js's.
 */
export function peopleOf(characters, selfId, takeOf, bodyScale) {
	const cast = [], takes = {};
	for (const c of characters ?? []) {
		if (!c || typeof c !== "object") continue;
		const { adaptedRig: _rig, rigImport: _import, ...row } = c;
		cast.push({ ...row, bodyScale: bodyScale(c) });
		if (c.id !== selfId && !c.hidden) {
			const take = takeOf(c.id);
			if (take?.schema === "cozyclay.take.v3") takes[c.id] = plainTake(take);
		}
	}
	return v3("peopleOf", { characters: cast, selfId: selfId ?? null, takes }).people;
}

/** spec-store.js createSpecStore(size): the editor's store of compiled specs and their full output parts (C7). */
export function createSpecStore(size) {
	const { store, size: kept } = v3("specStore", { op: "new", ...(size === undefined ? {} : { size }) });
	const op = (name, params) => v3("specStore", { op: name, store, ...params });
	return {
		size: kept,
		/** put(spec, framesAuto?) -> specId; framesAuto: the spec's frames were resolved from "auto" (the compile says so). */
		put: (spec, framesAuto = false) => op("put", { spec, framesAuto }).id,
		get: id => op("get", { id }).spec,
		keepParts: (id, parts) => { op("keepParts", { id, parts }); },
		parts: id => op("parts", { id }).parts,
	};
}
/** spec-store.js SPEC_STORE_SIZE. */
export const SPEC_STORE_SIZE = kernel ? createSpecStore().size : 64;

/**
 * repair-watch.js createRepairWatch() -> { note(compile) -> { say?, polish, install?: { specId, take } } }. The takes
 * stay here (the kernel keeps a token for each): the ones the watch no longer keeps are dropped.
 */
export function createRepairWatch() {
	const { watch } = v3("repairWatch", { op: "new" });
	const takes = new Map();
	let next = 0;
	return {
		note({ take, ...facts }) {
			const token = take ? ++next : null;
			if (token) takes.set(token, take);
			const answer = v3("repairWatch", { op: "note", watch, ...facts, take: token });
			const out = { ...(answer.say ? { say: answer.say } : {}), ...(answer.polish ? { polish: true } : {}), ...(answer.install ? { install: { specId: answer.install.specId, take: takes.get(answer.install.take) } } : {}) };
			const kept = new Set(answer.kept);
			for (const id of takes.keys()) if (!kept.has(id)) takes.delete(id);
			return out;
		},
	};
}

/** What a compile answers the MotionBricks fill (bricks.fill need.compile): { baked, frames: [{ P, R }], groups } of spec on model's rig and scene. */
export const bricksCompile = (model, scene, spec) => v3("bricksCompile", { model, scene, spec });
/** qa/geometry.js solePoints of pose { P, R } on model's rig: { heel, ball, tip }; side "Left" or "Right". */
export const solePoints = (model, { P, R }, side) => v3("solePoints", { model, P, R, side });
/** skills/index.js expandUse(spec, { sk, scene, lenient, auto }) on model's rig at body size `size`: { spec, used }. */
export const expandUse = (spec, { model, size = 1, scene, lenient = false, auto = false }) => v3("expandUse", { spec, model, size, scene: scene ?? { objects: {} }, lenient, auto });
