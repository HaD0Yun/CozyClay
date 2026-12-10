// The drawn shape of a Studio object as the motion writer is told it: parts, each a box { name, at, size, turn? }.
// tops.js measures one box per drawn mesh; here (the kernel's answers: crate cc-viewport lowvis_studio.rs over cc-told's
// port of this module, studio/parts.rs; src/kernel/lowvis-studio.js):
//   mergeParts(parts, max) -> at most max parts: the two whose box around both grows least are one part, again and again
//   propParts(parts, { size, own, yaw }) -> { centre, base } | null: the parts of a prop, or null when its box is its shape
// A part: { name, at: [x, y, z] its centre, size: [w, h, d] along its own axes, turn?: [x, y, z] degrees (the Studio's
// XYZ order) }, in metres. An object's measured parts are in its own frame (base pivot, its turn and none of its scale);
// a prop's are in the prop's own frame from its box centre (as an {on, at} place on it, engine-simple/parts.js).
import { moduleOf, studio } from "../../kernel/lowvis-studio.js";

const parts = moduleOf("lowvis.parts");

/** The most parts one object is told with: about 1 to 1.5 k characters of JSON for one object. */
export const MAX_PARTS = studio("lowvis.studioTables").maxParts;

/** The parts merged down to at most max (MAX_PARTS): a merged part is the box around both along the frame's axes, its
 *  name the names joined by "+" (engine-simple/parts.js answers to each), the first NAMES of them when it has more
 *  ("+<n> more" after them). More than SEEDS parts: the SEEDS largest each take the smaller ones whose box grows theirs
 *  least, before the pairs are merged (the pairs alone would take the cube of the count). Rounded to the millimetre and
 *  0.1 degree. */
export const mergeParts = (list, max = MAX_PARTS) => parts("mergeParts", list, max);

/**
 * The parts of a prop from its object's measured parts (own frame, base pivot), or null when there are none or the prop's
 * box is its shape (one part, square to it, within 10 mm of it on every side). size: the prop's box [w, h, d]; own: the
 * prop is the object's own box turned with it (scene.js turn flag), else the box square to the world: then the parts are
 * given only when the object stands at a turn of a multiple of 90 degrees about Y (yaw, degrees), turned with it.
 * -> { base: in the prop's frame from its base (y over it), centre: from its box centre (the scene's parts) }.
 */
export const propParts = (list, options) => parts("propParts", list, options);

/** Parts given from a box's base as from its centre, for a box h tall. */
export const atCentre = (list, h) => parts("atCentre", list, h);
