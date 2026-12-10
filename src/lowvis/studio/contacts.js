// Where a motion's bodies meet the objects it uses, read from the clip and the engine's per-frame facts (aux), and how far
// each of those places is from what the Studio draws (rule 6). Only geometry and ids: no object kinds or names.
// A body part meets a prop's box on a frame when
//   - the engine ties it there: a hand that holds the prop (aux.grips, aux.holders), a hand or a foot whose target is on
//     the prop (aux.reach entries with on), a joint the prop rides (aux.rides: once it is at its place, until a hand
//     takes it off or its next key);
//   - or it lies on or in the box for MIN_SPAN frames in a row: a hand (wrist to finger tip), a foot (its sole), the seat
//     (the Hips joint less the engine's seat height, with the Hips over the box's footprint).
// A contact row is one body part on one prop over frames, at one place in the prop's own frame: from the middle of its
// underside, x along its width, y up, z along its depth (the frame an object.sculpt recipe of it is written in). A row of
// a joint that carries the prop has that body part as the look draws it (cc-told studio/carried.rs; look: the look the bodies are drawn
// in): its size and the box it spans in that frame, and its gap is how far the drawn look is from that drawn part or
// sunk into it (a look round the part is at it).
// A free row (free: true) is no contact: while a body's seat meets a prop, a hand or a foot the engine holds at a target
// (an aux.reach entry) that is on no prop and no body, near no box (a foot: nor the floor), and keeps its place in that
// prop's frame for FREE_SPAN frames. It names where the motion holds that limb beside the object the body is on.
// The page measures the probes (gaps.js); this module tells them. Every answer is the kernel's (crate cc-viewport
// lowvis_studio.rs over cc-told's port of this module, studio/contacts.rs, which rebuilds the aux with the kernel's
// engine; src/kernel/lowvis-studio.js).
//   contactsOf(clip, aux, look)         Map(prop id -> [row]) for every prop a body meets
//   frameOf(p, f)                       a clip prop's own frame on a frame
//   auxOf(scene, spec, clip)            the engine's aux of a compiled clip, built again (null when it is not the same clip)
//   probesOf(clip, pid, rows, look)     the points (and drawn parts) a gap measure reads for one prop's rows, in its frame and the world
//   gapsOf(rows, probes, measured)      the rows' gaps from the drawn look, worst first (gap times frames)
//   contactLine(label, rows)            one line: where the bodies meet one object
//   gapLine(label, found)               one line: the contacts a drawn look misses, worst first
import { moduleOf } from "../../kernel/lowvis-studio.js";

const contacts = moduleOf("lowvis.contacts");

/** The pose of clip prop p at frame f: its base pivot (the middle of its underside) and turn, { o, q }. */
export const frameOf = (p, f) => contacts("frameOf", p, f);

/**
 * contactsOf(clip, aux, look) -> Map(prop id -> [{ who, part, from, to, at: [x, y, z], frames: [f], tied, free?, drawn? }]):
 * the clip's contacts and free rows (see the head of this file), longest first per prop. aux: the engine's (auxOf), or
 * null: only the parts on or in a box count then, and there are no free rows. A prop hidden on a frame (shown 0) has no
 * contact on it. drawn: of a joint that carries the prop, its drawn part { size, lo, hi, turn } (cc-told studio/carried.rs drawn_part).
 */
export const contactsOf = (clip, aux = null, look = null) => contacts("contactsOf", clip, aux, look);

/** The engine's aux of a clip compiled from scene (the motion writer's, as the compile read it) and spec, built again;
 *  null when the build fails or its bodies are not the clip's (the engine changed since, another body size). */
export const auxOf = (scene, spec, clip) => contacts("auxOf", scene, spec, clip);

/**
 * The points a gap measure reads for one prop's rows: { parts: [{ row, f, local: [[x, y, z]], world: [[x, y, z]] }],
 * seats: [{ row, f, local, world, up }] (the Hips, up: the seat height), inside: [{ who, group, f, local, world }] (bone
 * points of the bodies on their contact frames), solids: [{ row, f, local, world, t }] (the drawn part of a joint that
 * carries the prop: each solid's corners and triangles, cc-told studio/carried.rs; look: the look the bodies are drawn in) }, at
 * SAMPLES frames per row. local: in the prop's frame on that frame (a
 * tracked or attached object is drawn there); world: for an object that stands still, read against where it stands.
 */
export const probesOf = (clip, pid, rows, look = null) => contacts("probesOf", clip, pid, rows, look);

/** One line for the agent: where the bodies meet one object, at most ROWS rows, the longest first (a joint that carries
 *  it: its drawn part's size and span, turned when more than TURNED against the object's axes); then its free rows, at most FREE. */
export const contactLine = (label, rows) => contacts("contactLine", label, rows);

/**
 * The gaps of one object's rows from its drawn look: { gaps: [{ text, size, frames }] worst first (the larger gap times
 * its frames; sizes in m), within: the count of contact rows measured within GAP, free: the same for the free rows
 * farther than GAP from the drawn look }. measured: { parts: [d] per probes parts entry (each its points' signed
 * distances: negative inside), seats: [top | null] per seats entry (the drawn surface's height under the Hips, local),
 * inside: [d] per inside entry, solids: [g] per solids entry (the drawn part against the drawn look: their least
 * distance, 0 with the look round the part, or minus how deep the look's surface is in the part) } in the order
 * probesOf gave them.
 * A body group inside a drawn part weighs with the share of the sampled frames it is inside on.
 */
export const gapsOf = (rows, probes, measured) => contacts("gapsOf", rows, probes, measured);

/** One line for the agent: the gaps of one object ({ gaps, within, free }: gapsOf), at most GAPS, with the count of the
 *  rest and of the contacts within GAP, then at most FREE of its free rows off the look; null when none is off. */
export const gapLine = (label, found) => contacts("gapLine", label, found);
