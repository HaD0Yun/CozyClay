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
