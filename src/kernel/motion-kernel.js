// A character's keys and take as the page's panels and plain modules read them, answered by the kernel: the viewport
// module's `motion.*` methods (crate cc-viewport, motion.rs, over cc-pose's ports of motion/fix-weight.js,
// motion/fix-keys.js, motion/placement-keys.js, motion/pose-breakdown.js, motion/fingers.js, the range pin panel's
// preview check and domains/motion/take-source.js), one synchronous JSON call each. The module is loaded when this
// file is first imported (the same instance rig-kernel.js and the viewport use; Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";
import { mapTakeMetadata } from "./motion-input.js";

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
export const normalizeTakeSource = value => mapTakeMetadata(value, input => motion("motion.takeSource.normalize", { value: input ?? null }));

/** What a scene saves for a motion layer's take descriptor: its source, take id, timing edit and merged fixes, or null. */
export function savedTakeSource(descriptor) {
	if (!descriptor?.source) return null;
	const { studioTakeId, edit, baked } = descriptor;
	return mapTakeMetadata(descriptor.source, source => motion("motion.takeSource.saved", { descriptor: { source, studioTakeId, edit, baked } }));
}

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

// The motion layer's IK keys, range pins and residuals (cc-pose's port of domains/motion/motion-intent-codec.js:
// `motion.codec`). The page's live key map holds plain { x, y, z(, w) } values (no three.js): frame -> Map(track -> key).
const codec = (op, value) => motion("motion.codec", { op, value: value ?? null });
const keyPairs = keys => [...(keys ?? new Map())].map(([frame, tracks]) => [frame, [...(tracks ?? new Map())]]);

/** A layer's live IK state, empty: its decoded keys, the tracks they key, its pins and their residuals. */
export const emptyIkState = () => ({ keys: new Map(), tracked: new Set(), pins: new Map(), pinResiduals: new Map() });

/** `JSON.stringify(a) === JSON.stringify(b)`: two motion intents the same. */
export const sameMotionIntent = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** A character's motion layer with nothing in it. */
export const emptyMotionLayer = id => ({ id, take: null, fullTake: null, ikKeys: [], ikPins: [], ikPinResiduals: [], committedIkEdits: [], takeRecipe: null, takeVersions: [] });

/** The saved key rows as the live key map (rows and keys the Studio cannot read left out; quaternions normalized). */
export const decodeMotionKeys = rows => new Map(codec("decodeKeys", rows).map(([frame, tracks]) => [frame, new Map(tracks)]));

/** The live key map as the saved rows [{ frame, tracks }], frames in order. */
export const encodeMotionKeys = keys => codec("encodeKeys", keyPairs(keys));

/** A deep copy of the live key map, sharing nothing with it. */
export const copyMotionKeys = keys => structuredClone(keys ?? new Map());

/** A stamp of the live key map's content: equal stamps, equal keys. */
export const motionKeyStamp = keys => codec("stamp", keyPairs(keys));

/** The range pins the Studio can read, each a copy (pins: a Map or a list). */
export const encodeRangePins = pins => codec("encodeRangePins", pins instanceof Map ? [...pins.values()] : pins);

/** Saved range pins as id -> pin. */
export const decodeRangePins = rows => new Map(codec("decodeRangePins", rows instanceof Map ? [...rows.values()] : rows));

/** Saved range pin residuals as id -> [entry]. */
export const decodeRangePinResiduals = rows => new Map(codec("decodeRangePinResiduals", rows instanceof Map ? [...rows] : rows));

/** The IK chain tracks and the FK joint tracks a key can hold (ik.js IK_TRACKS and FK_TRACKS ids): { ik, fk }. */
export const ikTrackIds = () => motion("motion.ikTracks");
