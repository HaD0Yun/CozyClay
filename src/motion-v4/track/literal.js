// The v4 "literal compile": a RawTrack (world frame, store.js) is used as written. There is no motion3 solve here:
// compileSpec and runCompileJob never run, so no flow, auto, fixes, retime, repair or thinning can touch it.
//   rawOut           the `out` QA, measure and render read: takeOut plus empty diag/c and the tracked records moved
//   placedTake       the take v3 the editor plays for a character at its placement (bakeTake's frame, take.js): the
//                    kernel's (motion-kernel.js), re-exported here
//   rawCompile       what verify_result and frame_shot read of an installed raw take in place of a spec compile
// The reload hook (a saved source whose spec carries `raw` back into the installed take) is the kernel's too:
// motion-kernel.js compileRawTakeSource.
// Browser-safe: the editor loads it through install-action.js and take-source.js.
import { takeOut, trackPose } from "../../motion3/physics-frames.js";
import { groupsOf } from "../../motion3/scene.js";
import { compose, relative } from "../../motion3/carried.js";
import { skeletonFor } from "../../motion3/rigs/index.js";
import { decodeRawTrack } from "./codec.js";

const outs = new WeakMap();

/** The scene boxes of frame f: a record with a track (or under a group with one) stands where the track puts it. */
function movedBoxes(scene, groups, tracks, f) {
	const out = {};
	for (const [id, o] of Object.entries(scene.objects)) {
		const mover = [id, ...(o.ancestors ?? [])].find(k => tracks[k]?.pos); // a vis-only track moves nothing
		const pose = mover ? trackPose(tracks[mover], f) : null, rest = mover ? scene.objects[mover] ?? groups[mover] : null;
		out[id] = pose && rest ? { ...o, ...compose(pose, relative(rest, o)) } : o;
	}
	return out;
}

/**
 * rawOut(raw, records) -> Out | null: takeOut(raw, records) with diag and c on every frame, ctx.spec the raw's own
 * spec, and objectsAt (also ctx.objectsAt) moving each tracked record and its parts. Cached per (raw, records).
 * takeOut's own cached out is left as it was.
 */
export function rawOut(raw, records = []) {
	const kept = outs.get(raw);
	if (kept && kept.records === records) return kept.out;
	const base = takeOut(raw, records);
	if (!base) return null;
	const scene = base.ctx.scene, groups = groupsOf(scene), tracks = raw.objects ?? {}, boxes = new Map(), last = raw.frameCount - 1;
	const objectsAt = f => {
		const at = Math.max(0, Math.min(last, Math.round(f) || 0));
		if (!boxes.has(at)) boxes.set(at, movedBoxes(scene, groups, tracks, at));
		return boxes.get(at);
	};
	const frames = base.frames.map(frame => ({ ...frame, diag: {}, c: {} }));
	const out = { ...base, frames, objectsAt, ctx: { ...base.ctx, spec: raw.spec ?? base.ctx.spec, objectsAt } };
	outs.set(raw, { records, out });
	return out;
}

// placedTake (the take v3 for a character at its placement) is the kernel's: src/kernel/motion-kernel.js.
export { placedTake } from "../../kernel/motion-kernel.js";

/**
 * What a reader of an installed take gets from a lenient compile of its spec ({ out, timeline, qa, expanded }), for a take
 * whose spec carries `raw`: the track itself (rawOut over the Studio records), since that spec holds no keys to compile.
 * out is in the world of take.placement. null for any other take.
 */
export function rawCompile(take, records = []) {
	const sk = take?.spec?.raw ? skeletonFor(take.rig) : null;
	const out = sk ? rawOut(decodeRawTrack(take.spec.raw, sk), records) : null;
	return out && { out, timeline: [], qa: { groups: [] }, expanded: out.ctx.spec };
}
