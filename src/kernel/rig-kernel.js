// A character's rig as the page's plain modules read it, answered by the kernel: the viewport module's `rig.*` methods
// (crate cc-viewport, rig.rs, over cc-pose's ports of the rig index, the skeleton's forward kinematics and the baked
// take patches), one synchronous JSON call each. The module is loaded when this file is first imported (the same
// instance the viewport draws with; Node reads it from disk), so every call answers at once.
import { loadViewWasm } from "./view-wasm.js";
import { rig_points as rigPoints } from "./viewport/cc_viewport.js";

let kernel = null;
let reason = null;
let calls = 0;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's rig reads did not load: ${error?.message ?? error}`;
}

function rig(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's rig reads did not load");
	calls++;
	return kernel.view(method, params);
}

/** Whether the rig reads are answered by the kernel, how many calls it answered, and why not. */
export const rigKernelState = () => ({ kernel: Boolean(kernel), sign: kernel ? "kernel-rig-reads" : null, reason, calls });

/** The shipped rig file of `model` (x-bot-tpose.json's bones, landmarks and tips) as its JSON value, or null for any other model. */
export const rigFile = model => rig("rig.file", { model });

// skeletonFor answers one object per model until that model is registered again (callers compare skeletons by identity)
const skeletons = new Map();

/** The skeleton of a character model id ({ model, names, index, parent, ..., restWorldPos, ... }), or null for a body no rig drives. */
export function skeletonFor(model) {
	if (typeof model !== "string") return null;
	if (!skeletons.has(model)) skeletons.set(model, rig("rig.skeleton", { model }));
	return skeletons.get(model);
}

/**
 * Makes rig JSON `rig` (x-bot-tpose.json's shape) character model `id`: skeletonFor(id) answers its skeleton from now
 * on. A shipped id or a rig without bones and landmarks is refused (thrown, with the reason).
 */
export function registerRig(id, rigJson) {
	const sk = rig("rig.register", { id, rig: rigJson });
	skeletons.set(id, sk);
	return sk;
}

/**
 * Forward kinematics of skeleton `sk` (skeletonFor's): { P, R } per joint (null where none) for local `quats` and the
 * hips at `hips`; `{ turns: true }` adds Q, each joint's R as a quaternion [x, y, z, w].
 */
export function fk(sk, quats, hips, { turns = false } = {}) {
	return rig("rig.fk", { model: sk.model, quats, hips: Array.from(hips), ...(turns ? { turns: true } : {}) });
}

/**
 * fk's P alone, for a reader that poses a take once a frame: the same points, without JSON. Every quaternion must be
 * given (4 numbers); a joint fk sets no point for is a hole, as in fk's P.
 */
export function fkPoints(sk, quats, hips) {
	if (!kernel) throw new Error(reason ?? "the kernel's rig reads did not load");
	const flat = new Float64Array(quats.length * 4);
	quats.forEach((q, j) => flat.set(q, j * 4));
	calls++;
	const out = rigPoints(sk.model, flat, Float64Array.from(hips)), P = [];
	for (let j = 0; j * 4 < out.length; j++) if (out[j * 4] === 1) P[j] = [out[j * 4 + 1], out[j * 4 + 2], out[j * 4 + 3]];
	return { P };
}

/** The compiled take with its `baked` patches (merged fixes) written in: the same take object when there are none. */
export function applyBaked(take) {
	if (!take || !Array.isArray(take.baked) || !take.baked.length || !take.rot) return take;
	// the arrays stay here: the kernel answers the places the patches write
	const rot = new Float32Array(take.rot), hips = new Float32Array(take.hips);
	const out = rig("rig.baked", { take: { bones: take.bones, frameCount: take.frameCount, baked: take.baked }, rotLength: rot.length, hipsLength: hips.length });
	if (!out) return take;
	for (const [i, value] of out.rot) rot[i] = value;
	for (const [i, value] of out.hips) hips[i] = value;
	return { ...take, rot, hips };
}

// An imported character's rig (src/motion3/rigs ported to the kernel: cc-motion v3/rigs). Each answer is the JS
// module's own answer; a refusal is thrown with its words (code INVALID_ARGUMENT).

/** The rig templates a user may force (the template ids). */
export const rigTemplateIds = () => rig("rig.templates", {});

/** adaptRig(raw, { template }): { rig, template, report } of a source skeleton in any supported naming convention. */
export const adaptRig = (raw, { template } = {}) => rig("rig.adapt", { raw, ...(template ? { template } : {}) });

/**
 * A loaded scene's skeleton as adaptRig's raw: { raw, unitsDetected, extent, template, sources, scaled }. `nodes` lists
 * the scene's nodes in walk order, each { name, parent (node index or -1), position [3], quaternion [4], scale [3],
 * joint }; humanoid { humanBone: bone name } renames the first joint of that name; opts { units?, model? }.
 */
export const readNodeSkeleton = (nodes, { humanoid, units, model } = {}) => rig("rig.readSkeleton", { nodes, ...(humanoid ? { humanoid } : {}), ...(units !== undefined ? { units } : {}), ...(model ? { model } : {}) });

/** A glTF file's JSON skeleton as adaptRig's raw (as readNodeSkeleton answers); opts { units?, model?, skin? }. */
export const readGltfSkeleton = (gltf, { units, model, skin } = {}) => rig("rig.readSkeleton", { gltf, ...(units !== undefined ? { units } : {}), ...(model ? { model } : {}), ...(skin !== undefined ? { skin } : {}) });

/** ensureRig(model, rig) -> skeletonFor(model): registers the rig unless the same JSON is registered as it already. */
export function ensureRig(model, rigJson) {
	const sk = rig("rig.ensure", { model, rig: rigJson });
	// the same skeleton object while the rig is the same one (callers compare skeletons by identity)
	const was = skeletons.get(model);
	if (was && JSON.stringify(was) === JSON.stringify(sk)) return was;
	skeletons.set(model, sk);
	return sk;
}

/** ownSize(size): whether a body `size` times its rig's own is the rig's own body. */
export const ownSize = size => rig("rig.ownSize", { size: Number.isFinite(size) ? size : null });

/** sizedRig(model, size): { id, rig } of the rig at `size` times its own, or null for a body no rig drives. */
export const sizedRig = (model, size) => rig("rig.sized", { model, size });

/** skeletonAt(model, size): the skeleton of a body `size` times model's own (registered at that size), or null. */
export function skeletonAt(model, size = 1) {
	if (ownSize(size)) return skeletonFor(model);
	const sized = sizedRig(model, size);
	return sized && ensureRig(sized.id, sized.rig);
}

/** unitTake(take, model, size): a take baked at `size` back in the rig's own size, with its size on it. */
export function unitTake(take, model, size) {
	if (ownSize(size)) return take;
	const out = rig("rig.unitTake", { take: { hips: Array.from(take.hips) }, model, size });
	return { ...take, rig: model, hips: Float32Array.from(out.hips), scale: size };
}

/** Whether rig JSON `rigJson` as model `model` builds its skeleton and retarget plan and plays its bind (no registering). */
export const retargetCheck = (model, rigJson, raw, report) => rig("rig.retargetCheck", { model, rig: rigJson, raw, report });

/** The retarget plan of registered model `model` kept by the kernel: { axes, k, shift } (the source's top joint's parent space). */
export const retargetPlan = (model, raw, report) => rig("rig.retargetPlan", { model, raw, report });

/** One frame of a take on the source's own bones: { quats (per raw bone, null keeps its bind), hips: { bone, position } }, or null. */
export const retargetFrame = (model, quats, hips) => rig("rig.retarget", { model, quats, hips: Array.from(hips) });
// ---- a take's timing edit and merged fixes (take-edit.js, take-baked.js): the viewport module's `take.*` methods
// (crate cc-viewport, take.rs, over cc-pose's ports), one synchronous JSON call each. Where the JS answered the same
// object for "no change", these answer the object they were given.

const takeEdit = (op, params) => rig("take.edit", { op, ...params });
const plainArrays = track => Object.fromEntries(Object.entries(track ?? {}).map(([k, a]) => [k, Array.from(a)]));

/** A new timing edit of a take of `frames` source frames: one segment, the whole take at speed 1 (throws otherwise). */
export const createTakeEdit = frames => takeEdit("create", { frames });
/** The edit's timeline frames (0 for no edit). */
export const takeEditDuration = edit => (Array.isArray(edit) ? takeEdit("duration", { edit }) : 0);
/** Each segment with where it sits on the timeline (inclusive frames). */
export const takeEditLayout = edit => takeEdit("layout", { edit });
/** Split the segment under timeline frame `frame` there; the same edit when no segment splits there. */
export const splitTakeEdit = (edit, frame) => takeEdit("split", { edit, frame }) ?? edit;
/** One segment at `speed` (0.1..4 in 0.1 steps; throws outside). */
export const setSegmentSpeed = (edit, id, speed) => takeEdit("speed", { edit, id, speed });
/** Drop one segment; the same edit when it is the last one or no segment has that id. */
export const removeSegment = (edit, id) => takeEdit("remove", { edit, id }) ?? edit;
/** Keep timeline frames start..end (inclusive) of the edited take (throws outside it). */
export const trimTakeEdit = (edit, start, end) => takeEdit("trim", { edit, start, end });
/** Encoded frame keys ([{ frame, ... }]) through an edit change. */
export const remapFrameKeys = (keys, previous, next) => takeEdit("remap", { keys, previous, next });
/** Whether an edit plays the take as compiled (no edit does). */
export const isIdentityEdit = (edit, frames) => takeEdit("identity", { edit: edit ?? null, frames });
/** A saved edit checked against a take of `frames` source frames; null when it is not one. */
export const normalizeTakeEdit = (value, frames) => takeEdit("normalize", { value: value ?? null, frames });

/** The (fractional) source frame a timeline frame shows. */
export const timelineToSource = (edit, frame) => takeEdit("toSource", { edit, frame });
/** The timeline frame that shows a source frame; null when no segment covers it (cut away). */
export const sourceToTimeline = (edit, source) => takeEdit("toTimeline", { edit, source });
/** The speed that plays a segment across `frames` timeline frames (the stretch grip). */
export const segmentSpeedForFrames = (segment, frames) => takeEdit("speedForFrames", { segment, frames });
/** The fewest timeline frames a trim keeps (TRIM_MIN_FRAMES). */
export const trimMinFrames = () => takeEdit("trimMin", {});

/** The take as its edit plays it: the same take object when there is no edit. */
export function renderTakeEdit(take) {
	if (!take || take.editRendered || !Array.isArray(take.edit)) return take;
	const objects = Object.fromEntries(Object.entries(take.objects ?? {}).map(([id, track]) => [id, plainArrays(track)]));
	const out = takeEdit("render", { take: { frameCount: take.frameCount, bones: take.bones, edit: take.edit, rot: Array.from(take.rot), hips: Array.from(take.hips), objects } });
	if (!out) return take;
	const typed = (k, a) => (k === "vis" || k === "hold" || k === "world" ? Uint8Array.from(a) : Float32Array.from(a));
	return { ...take, frameCount: out.frameCount, frames: out.frameCount, rot: Float32Array.from(out.rot), hips: Float32Array.from(out.hips),
		objects: Object.fromEntries(Object.entries(out.objects).map(([id, track]) => [id, Object.fromEntries(Object.entries(track).map(([k, a]) => [k, typed(k, a)]))])),
		edit: out.edit, editRendered: true };
}

/** Saved merged fixes checked; null when there are none (or they are not patches). */
export const normalizeBaked = value => rig("take.baked", { op: "normalize", value: value ?? null });

/** A patch read on the timeline ({ bones, start, end, rot, hips? }) as a patch in source frames. */
export const sourcePatch = (patch, edit, sourceFrames) => rig("take.baked", { op: "sourcePatch", patch: { ...patch, rot: Array.from(patch.rot), hips: patch.hips ? Array.from(patch.hips) : null }, edit: edit ?? null, sourceFrames });
// castRig answers one record per character and skeleton, so `rigs[id] === rig` reads as the mounted rig's identity did
const castRigs = new Map();

/**
 * The rig a character on stage stands on, as the page's `rigs` holds it (the hidden three.js rig's clone before):
 * `{ id, model, skeleton, posable }` with skeletonFor(model)'s skeleton, or null when the kernel has none for the model
 * (a proxy figure, a model it does not know). `posable`: Pose mode can pose it (cc-pose `posable`: the rig it builds
 * carries the bind, as the three.js rig's userData.poseBind said). `rigJson` (an imported character's adapted rig) is registered for its
 * model first when the kernel has no skeleton for it yet; a rig it refuses leaves the character without one.
 */
export function castRig(id, model, rigJson = null) {
	let skeleton;
	try {
		skeleton = skeletonFor(model) ?? (rigJson ? registerRig(model, rigJson) : null);
	} catch {
		return null;
	}
	if (!skeleton) return null;
	const held = castRigs.get(id);
	if (held?.model === model && held.skeleton === skeleton) return held;
	const cast = Object.freeze({ id, model, skeleton, posable: rig("rig.posable", { model }) });
	castRigs.set(id, cast);
	return cast;
}
