// The cast's reads and the take timing edits as the page's plain modules ask them, answered by the kernel: the viewport
// module's `cast.*` and `motion.timing*` methods (crate cc-viewport, cast.rs, over cc-pose's ports of prompt-cast.js,
// commands/elements/take-read.js, domains/cast-placement.js and commands/motion-timing.js), one synchronous JSON call
// each. The module is loaded when this file is first imported (the same instance the viewport draws with; Node reads
// it from disk), so every call answers at once. Values go through JSON: a field that is not JSON comes back as JSON
// makes it (undefined left out, a typed array as an object).
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's cast reads did not load: ${error?.message ?? error}`;
}

function cast(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's cast reads did not load");
	return kernel.view(method, params);
}

/** part-colours.js PART_COLOURS: { part, bones, hex, hue } per part, the table a captured frame travels with. */
export const PART_COLOURS = Object.freeze(cast("cast.partColours", {}).map(entry => Object.freeze(entry)));

// what a prompt subject reads of a character (a live cast row also carries its session take, which is not sent)
const subjectOf = character => (character && typeof character === "object" ? { subject: character.subject, pose: character.pose, hidden: character.hidden } : character);

/** One { description, posePhrase } per visible character, in cast order; with none visible, `fallback`'s alone. */
export const promptSubjects = (characters, fallback) => cast("cast.promptSubjects", { characters: characters.map(subjectOf), ...(fallback === undefined ? {} : { fallback: subjectOf(fallback) }) });

/** A motion layer's take descriptor as a document read answers it (its source by spec id; named: spec and placement too). */
export const readTake = (take, named) => (take == null ? take : cast("cast.readTake", { take, named: Boolean(named) }));

// Select rows first. Project live takes and redact their raw tracks in one
// kernel call so a document read never brings the full animation back to JS.
export function readCastTakes(characters, named, { motion } = {}) {
	if (!Array.isArray(characters)) return characters;
	const ids = characters.map(row => row?.id);
	const input = { characters, named: ids.filter(id => named(id)) };
	if (Array.isArray(motion)) {
		const wanted = new Set(ids.map(id => id ?? null));
		input.characters = characters.map(row => (row?.motionTake ? { ...row, motionTake: null } : row));
		// Keep the layer order. A later row for the same id takes precedence,
		// including a clear. The undo copy (fullTake) never supplies a live take.
		input.motion = motion.filter(row => wanted.has(row?.id ?? null)).map(row => ({ id: row?.id, take: row?.take }));
	}
	return cast("cast.readCastTakes", input);
}

/** A stage as a read answers it: its cast's takes read as above, without the file's figureBody mark. */
export const readStage = (stage, named) => (stage == null || typeof stage !== "object" ? stage
	: cast("cast.readStage", { stage, named: (Array.isArray(stage.characters) ? stage.characters : []).map(row => row?.id).filter(id => named(id)) }));

/**
 * cast-placement.js redirect: for a character with placement rows `rows` and no take, a patch that moves it (x, z, rot)
 * at `frame` becomes the placement key { x, z, rot } there; answers { key, patch } (the patch left), or null.
 */
export const placementRedirect = (rows, frame, patch, hasTake) => cast("cast.redirect", { rows: rows ?? [], frame, patch, hasTake: Boolean(hasTake) });

/** The timing actions' declarations (motion.cut, motion.setSegmentSpeed, motion.removeSegment, motion.trim, motion.resetTiming). */
export const timingDeclarations = Object.freeze(cast("motion.timingDeclarations", {}));

/**
 * One timing action on a layer's take descriptor `take` and IK keys `ikKeys`, the full take having `frames` frames
 * (null: none): { receipt, write: { take, ikKeys } | null, follow: { oldEnd, newEnd } | null } or { refused: { code, message } }.
 */
export const runTiming = (action, args, take, ikKeys, frames) => cast("motion.timing", { action, args, take: take ?? null, ikKeys: ikKeys ?? [], frames: Number.isFinite(frames) ? frames : null });
