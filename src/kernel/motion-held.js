// The held framing's reads of installed takes and a raw take's compile result, answered by the kernel: the
// `motion.v3.heldSubjects`, `heldCamera`, `rawCompile`, `fitHeld` and `heldIssues` methods of the kernel module (crate cc-kernel
// motion_held.rs over cc-motion v3 bound subjects.rs and raw_out.rs, the ports of shot-held.js compiledSubjects,
// literal.js rawOut / rawCompile and motion3/shot-framing.js fitHeld / heldIssues). One synchronous JSON call each.
// A compile result crosses as data: `{ f0, frames: [[P]...], boxes: [{ id: box | null }...] }`; `asOut` gives it the
// shape of a compile's `out` the camera calls read (kernel/bind/camera.js compileOf).
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";
import { takeInput } from "./motion-input.js";
import { skeletonFor } from "./rig-kernel.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadKernelWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's held framing did not load: ${error?.message ?? error}`;
}

function v3(name, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's held framing did not load");
	return kernelResult(kernel.call({ method: `motion.v3.${name}`, params }));
}

/**
 * A compile result's data as a compile's `out`: frames[k].s ({ P, R } where the data has turns), f0, objectsAt(f) and
 * ctx { sk (a raw track's rig skeleton, rig-kernel.js), spec, scene, objectsAt }; `data` keeps the data.
 */
export function asOut(data) {
	if (!data) return null;
	const f0 = data.f0 ?? 0, frames = data.frames.map((P, k) => ({ s: data.turns ? { P, R: data.turns[k] } : { P } })), boxes = data.boxes ?? [];
	const objectsAt = f => boxes[Math.max(0, Math.min(boxes.length - 1, Math.round(f - f0) || 0))] ?? {};
	// a raw track's out (with turns) is on its rig's own skeleton; the merged out of the held framing carries none
	const sk = data.turns && data.model ? skeletonFor(data.model) : null;
	return { ...data, f0, frames, objectsAt, ctx: { sk, spec: data.spec, scene: data.scene, objectsAt }, data };
}

/**
 * shot-held.js compiledSubjects for these subjects ([{ character, take }], character with `bodyScale`, figure.js):
 * the merged out's data { characters: [ids], model, f0, frames, boxes }, or null. With sampleFrames,
 * other slots stay empty, preserving timeline indices. Omit it for a full camera path.
 */
export const heldSubjects = (subjects, records, frameCount, requireAll, fps = 24, sampleFrames) =>
	v3("heldSubjects", inputs(subjects, records, frameCount, requireAll, fps, sampleFrames));

function inputs(subjects, records, frameCount, requireAll, fps, sampleFrames) {
	return { subjects: subjects.map(({ character, take }) => ({ character, take: takeInput(take) })), records: records ?? [], frameCount, requireAll: Boolean(requireAll), fps, sampleFrames };
}

/** Fit a new camera or check an existing one. Only the result and a missed shot's travel span cross the bridge. */
export function heldCamera(subjects, records, frameCount, frames, opts, cam) {
	return v3("heldCamera", { ...inputs(subjects, records, frameCount, !cam || opts?.gestureRoom, 24, frames), opts, cam });
}

/**
 * literal.js rawCompile(take, records): { out, timeline: [], qa: { groups: [] }, expanded } for an installed take whose
 * spec carries `raw` (out: asOut of the track's data, joints only), else null. A raw track that does not fit its rig
 * throws RAW_TRACK_INVALID.
 */
export function rawCompile(take, records = []) {
	const answer = v3("rawCompile", { take: takeInput(take), records });
	return answer && { ...answer, out: asOut(answer.out) };
}

// Ordinary scene geometry stays in the kernel for the entire fit. Only a
// caller providing custom hits functions needs the question/answer protocol.
function withSolids(op, params, solids, records) {
	if (!solids) return v3(op, { ...params, records: records ?? [] });
	const ids = Object.keys(solids), hits = [];
	for (let round = 0; round < 64; round++) {
		const answer = v3(op, { ...params, solids: { ids, hits } });
		if (!answer || !Array.isArray(answer.$needs)) return answer;
		for (const [id, box, eye, p] of answer.$needs) hits.push([id, box, eye, p, Boolean(solids[id].hits(box, eye, p))]);
	}
	throw new Error(`${op}: the kernel kept asking for sight lines through solids`);
}

/** shot-framing.js fitHeld(out, frames, opts) over asOut(heldSubjects(...)): { eye, lookAt, chosen, lensFactor, hidden, outOfFrame } or null. */
export function fitHeld(out, frames, { records, solids, ...opts }) {
	return withSolids("fitHeld", { subjects: out.data, frames, opts }, solids, records);
}

/** shot-framing.js heldIssues(out, { eye, lookAt }, frames, { tanV, aspect, records, solids }): { hidden, outOfFrame }. */
export function heldIssues(out, { eye, lookAt }, frames, { tanV, aspect, records, solids } = {}) {
	return withSolids("heldIssues", { subjects: out.data, cam: { eye, lookAt }, frames, opts: { tanV, aspect } }, solids, records);
}
