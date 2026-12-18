// A lowvis clip as the Studio takes it, answered by the kernel: the viewport module's `lowvis.*` methods (crate
// cc-viewport, cast.rs, over cc-told's ports of src/lowvis/studio/take.js and attach.js), one synchronous JSON call each.
// The module is loaded when this file is first imported (Node reads it from disk), so every call answers at once.
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's lowvis reads did not load: ${error?.message ?? error}`;
}

function lowvis(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's lowvis reads did not load");
	return kernel.view(method, params);
}

// a clip's tracks may be typed arrays: the kernel is sent their numbers
const plain = value => JSON.parse(JSON.stringify(value, (_, x) => (ArrayBuffer.isView(x) ? Array.from(x) : x)));

/** The rig a lowvis clip's track is of: the Studio's own X Bot skeleton. */
export const TRACK_RIG = "x-bot-tpose";

/** The bind turn (local) of each hand's middle finger's first joint, which handsClosed reads the curl against. */
export const MIDDLE_BIND = Object.freeze(lowvis("lowvis.middleBind", {}));

/**
 * clipTrack(clip, index) -> RawTrack { schema, fps, frameCount, rig, bones, rot, hips, objects, scale? } for character
 * `index` of a lowvis.clip.v1 (rot: 65 local quaternions a frame, hips: the Hips joint's world place), Float32 tracks.
 */
export function clipTrack(clip, index) {
	const track = lowvis("lowvis.clipTrack", { clip: plain(clip), index });
	return { ...track, rot: Float32Array.from(track.rot), hips: Float32Array.from(track.hips) };
}

const table = lowvis("lowvis.attachTable", {});
/** Lowvis joint -> the Studio's attach bone on it, in the order a carrier is chosen when two bones hold a prop equally still. */
export const ATTACH_BONE_OF = Object.freeze(Object.fromEntries(table.bones));
/** The most a prop's place (m) and turn (degrees) in a bone's frame may vary over the clip for it to ride that bone. */
export const STILL = Object.freeze(table.still);

/** A unit quaternion as the Studio's XYZ Euler angles in degrees { rotX, rot, rotZ }. */
export const eulerXYZ = quat => lowvis("lowvis.eulerXYZ", { quat: Array.from(quat) });

/** The world turn, on frame 0, of an object attached to `bone` of clip character c with turn `quat`, or null. */
export const turnOnBone = (c, bone, quat) => lowvis("lowvis.turnOnBone", { character: plain(c), bone, quat: Array.from(quat) });

/**
 * attachOf(clip, prop, poseAt) -> null, or { index, joint, bone, local: { x, y, z, rotX, rot, rotZ }, drift: { place, turn } }:
 * the bone of the one character that carries the prop the whole clip and holds it still. poseAt(f) -> { pos, quat }: the
 * Studio object's world pose at frame f, asked for every frame.
 */
export function attachOf(clip, prop, poseAt) {
	const poses = Array.from({ length: clip.frameCount }, (_, f) => { const at = poseAt(f); return [Array.from(at.pos), Array.from(at.quat)]; });
	return lowvis("lowvis.attachOf", { clip: plain(clip), prop: plain(prop), poses });
}
