// A character's keys and take as the page's panels and plain modules read them, answered by the kernel: the viewport
// module's `motion.*` methods (crate cc-viewport, motion.rs, over cc-pose's ports of motion/fix-weight.js,
// motion/fix-keys.js, motion/placement-keys.js, motion/pose-breakdown.js, motion/fingers.js, the range pin panel's
// preview check and domains/motion/take-source.js), one synchronous JSON call each. The module is loaded when this
// file is first imported (the same instance rig-kernel.js and the viewport use; Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's motion reads did not load: ${error?.message ?? error}`;
}

function motion(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's motion reads did not load");
	return kernel.view(method, params);
}
const finiteOrNull = value => (Number.isFinite(value) ? value : null);

/** The body parts a fix row opens for, in body order (fix-weight.js FIX_PARTS). */
export const FIX_PARTS = Object.freeze(kernel ? motion("motion.fixParts") : []);

/** The corrections of a layer's IK key rows, in frame order: { id, takeId, frame, before, after, start, end, tracks }. */
export const islandsOf = (rows = [], frameCount = Infinity) => motion("motion.islands", { rows, frameCount: finiteOrNull(frameCount) });

/** The frames of each part's plain (non-fix) keys: Map(part -> sorted frames). */
export const partKeyFrames = (rows = []) => new Map(motion("motion.partKeyFrames", { rows }));

/** The fix keys of a layer's IK key rows by part: Map(part -> [{ frame, rest, tracks }]), body order. */
export const partKeysOf = (rows = []) => new Map(motion("motion.partKeys", { rows }));

/** Rows saved by the band model as fix keys of the same shape; rows without band keys come back as they are. */
export function convertBandKeys(rows = [], last = Infinity) {
	if (!rows.some(row => Object.values(row?.tracks ?? {}).some(key => key?.fix && !key.fix.kf))) return rows;
	return motion("motion.convertBandKeys", { rows, last: finiteOrNull(last) });
}

/** The placement track's id among the IK keys. */
export const PLACEMENT_TRACK = "placement";

/** The placement keys of the motion store's JSON IK keys ([{ frame, tracks }]), in frame order: [{ frame, x, z, rot }]. */
export const placementRows = (ikKeys = []) => motion("motion.placementRows", { ikKeys });

/** The placement at `frame` (fractional frames too), or null without keys. */
export const samplePlacement = (rows, frame) => (rows?.length ? motion("motion.samplePlacement", { rows, frame }) : null);

/** Nearest keys on opposite sides of the playhead: { before, after, weight }, or null. */
export const breakdownNeighbors = (keyedFrames, frame) => motion("motion.breakdownNeighbors", { frames: keyedFrames, frame });

/** The finger panel's presets: { open, fist, point }, each a curl per finger name. */
export const FINGER_PRESETS = Object.freeze(kernel ? motion("motion.fingerPresets") : {});

/** The frames of a layer's IK key rows that hold a key, sorted (the timeline's markers). */
export const ikKeyframes = (ikKeys = []) => motion("motion.keyframes", { ikKeys });

/** Two Pin previews show the same thing (the panel re-previews after every frame commit). */
export const sameRangePinPreview = (a, b) => motion("motion.sameRangePinPreview", { a: a ?? null, b: b ?? null });

/** A saved take source checked (with the Studio take id it carried), or null when it is not one. */
export const normalizeTakeSource = value => motion("motion.takeSource.normalize", { value: value ?? null });

/** What a scene saves for a motion layer's take descriptor: its source, take id, timing edit and merged fixes, or null. */
export const savedTakeSource = descriptor => (descriptor?.source ? motion("motion.takeSource.saved", { descriptor }) : null);

const OBJECT_ARRAYS = { pos: Float32Array, quat: Float32Array, world: Uint8Array, vis: Uint8Array };

/**
 * A source with a raw track compiled into the installed take (with `frames`), its arrays typed as the JS made them; null
 * where it does not compile; undefined for a source without a raw track (the compiler's, not the kernel's).
 */
export function compileRawTakeSource(source) {
	const take = motion("motion.takeSource.compileRaw", { source: source ?? null });
	if (take?.notRaw) return undefined;
	if (!take) return null;
	const objects = Object.fromEntries(Object.entries(take.objects ?? {}).map(([id, track]) => [id, Object.fromEntries(Object.entries(track).map(([k, v]) => [k, OBJECT_ARRAYS[k] ? OBJECT_ARRAYS[k].from(v) : v]))]));
	return { ...take, rot: Float32Array.from(take.rot), hips: Float32Array.from(take.hips), objects };
}

/**
 * literal.js placedTake(raw, placement, meta): the take v3 for a character placed at `placement` ({ position, yaw }) from
 * a decoded raw track (codec.js decodeRawTrack), its arrays typed as the JS made them; meta's fields last.
 */
export function placedTake(raw, placement = { position: [0, 0, 0], yaw: 0 }, meta = {}) {
	const objects = Object.fromEntries(Object.entries(raw.objects ?? {}).map(([id, track]) => [id, Object.fromEntries(Object.entries(track).map(([k, v]) => [k, v ? Array.from(v) : v]))]));
	const take = motion("motion.placedTake", { raw: { ...raw, rot: Array.from(raw.rot), hips: Array.from(raw.hips), objects }, placement: placement ?? null, meta });
	const typed = Object.fromEntries(Object.entries(take.objects ?? {}).map(([id, track]) => [id, Object.fromEntries(Object.entries(track).map(([k, v]) => [k, OBJECT_ARRAYS[k] ? OBJECT_ARRAYS[k].from(v) : v]))]));
	return { ...take, rot: Float32Array.from(take.rot), hips: Float32Array.from(take.hips), objects: typed };
}
