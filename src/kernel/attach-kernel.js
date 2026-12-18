// A carried prop's frames as the objects domain asks them, answered by the kernel: the viewport module's `attach.*`
// methods (crate cc-viewport, attach.rs, over cc-view's port of the attach arithmetic, scene/stage_attach_frames.rs).
// The frames themselves are the kernel view's (App.jsx attachFrameRef and propWorldRef: `measure.attach`,
// `measure.world`); here a matrix is `{ elements }`, its 16 numbers column-major as three.js lays a Matrix4 out (App.jsx
// studioBounds still applies one to a three.js Box3). The module is loaded when this file is first imported (the
// same instance the viewport draws with; Node reads it from disk), so every call answers at once.
import { SCENE_ATTACH_BONES } from "./doc-store.js";
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's attach arithmetic did not load: ${error?.message ?? error}`;
}

function attach(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's attach arithmetic did not load");
	return kernel.view(method, params);
}

/** The rig rows that ARE an attach frame: `rig.<track id>`, the same camel
 * spellings SCENE_ATTACH_BONES uses. The group rows above them (rig.torso,
 * rig.leftArm …) name a limb, not a frame, so they are deliberately absent. */
export const ATTACH_BONE_ROWS = new Map(SCENE_ATTACH_BONES.map((bone) => [`rig.${bone}`, bone]));

/** The `out` the page's frame readers (attachFrameRef, propWorldRef: `out.fromArray(numbers)`) write into: it answers
 * a new matrix `{ elements }` of those numbers. */
export const MATRIX_OUT = Object.freeze({ fromArray: (numbers) => ({ elements: Array.from(numbers) }) });

/** A matrix's 16 numbers. */
const numbersOf = (matrix) => (matrix == null ? null : Array.from(matrix.elements));

/** A prop's placement as a matrix `{ elements }` — the same compose the stage draws it with (position, XYZ euler in
 * degrees, per-axis scale). */
export function sceneObjectMatrix(object) {
	return { elements: attach("attach.objectMatrix", { object }) };
}

/**
 * The nine channels rewritten so a prop does not MOVE when it changes frames.
 *
 * `world` is where the prop actually IS (the kernel view's drawn group), not recomputed from its numbers, so every drop
 * is one conversion into the frame it joins. Returns null when the frame it needs is missing — converting against a
 * rig that is not on stage would be the jump this exists to prevent — and the caller then refuses the whole drop.
 * Rounded to 1e-6, so a typed 1.5 stays 1.5 through a pick-up and put-down; null when the matrix is not a placement.
 */
export function attachPlacementPatch(world, target, frameOf) {
	if (!world) return null;
	let frame = null;
	if (target) {
		frame = frameOf?.(target.characterId, target.bone ?? null, MATRIX_OUT) ?? null;
		if (!frame) return null;
	}
	return attach("attach.placement", { world: numbersOf(world), frame: numbersOf(frame) });
}

/**
 * Write a computed placement straight onto the record, around
 * updateSceneObject. Deliberate, and the only call site allowed to: those
 * limits are WORLD limits (y floors at the deck, x/z stay inside the room),
 * and while a prop is attached its numbers are a LOCAL transform in a bone
 * frame — a hand rides 1.3 m above the deck, so a carried prop's local y is
 * routinely negative and clamping it to the floor IS the visual jump the
 * conversion exists to prevent. Every value here comes out of a decomposed
 * matrix, so the record shape is sound by construction.
 */
export function placeSceneObject(objects, id, placement) {
	if (!placement) return objects;
	let changed = false;
	const next = objects.map((object) => {
		if (object.id !== id) return object;
		if (Object.entries(placement).every(([key, value]) => object[key] === value)) return object;
		changed = true;
		return { ...object, ...placement };
	});
	return changed ? next : objects;
}
