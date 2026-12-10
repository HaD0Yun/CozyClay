// A clip's line (clip.js lines) as Studio objects: one thin box per segment, named "<line id>~<k>", each moved by a
// track of a take as any prop that moves (install.js), so the Studio draws, plays, saves and loads it with no object of
// a new kind. scene.js tells such a set back as the one line it is (studioLines), not as its segments, and outside the
// count of props it lists. Every answer is the kernel's (crate cc-viewport lowvis_studio.rs over cc-told's port of
// this module, studio/line_objects.rs; src/kernel/lowvis-studio.js).
import { moduleOf } from "../../kernel/lowvis-studio.js";

const lines = moduleOf("lowvis.lines");

/** The segments of clip line l as clip props: { id, size: [length + thick, thick, thick], pos: [F*3], quat: [F*4], by,
 *  shown? }, each a box along its own X from point k to point k + 1 on every frame. */
export const lineSegments = (l, F) => lines("lineSegments", l, F);

/** Line l of a clip on frame f as boxes { c, q, size }, one per segment from its point k to k + 1 (its own X along
 *  that), as long as the segment and as thick as the line plus that thickness along it (at least min thick). */
export const lineBoxes = (l, f, min = 0) => lines("lineBoxes", l, f, min);

/** The lines among the Studio's object rows: the segments named by segmentName of a line the scene of a playing take
 *  has (lines: Map(id -> that scene's line prop)), and any other whole set of them (4 or more, numbered from 0 with none
 *  missing: a line no take plays any more), whose length and thickness are then read off the boxes themselves.
 *  -> { props: [{ id, line, at }], ids: { <line id>: { ids: [Studio ids in order], length, thick } }, rows: Set of the
 *  rows taken }. at: the middle of the segments' places as the Studio holds them now. */
export function studioLines(rows, kept) {
	const { props, ids, taken } = lines("studioLines", rows, kept);
	return { props, ids, rows: new Set(taken.map(i => rows[i])) };
}
