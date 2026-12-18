// How far points are from what the stage draws of an object, for the contact gaps of a motion (contacts.js; rule 6).
// The drawn meshes of the object's group (visible, layer 0, not a nested object; a scatter's instances each), in the
// object's own frame: its base pivot and turn without its scale, so every number is in metres, the frame a sculpt
// recipe of it is written in. No object kinds or names: only the geometry. Measured by the kernel on the scene the
// page's viewport session draws (crate cc-measure page.rs over cc-told's port of contactGaps;
// src/kernel/measure-kernel.js).
//   contactGaps() -> query(args): the live query contact_gaps
import { measureKernel } from "../../kernel/measure-kernel.js";
import { drawn } from "./tops.js";

/**
 * The live query contact_gaps: args { objects: [{ id, points: [[[x, y, z], ...], ...], columns: [[x, z, y], ...], solids:
 * [[{ v, t }, ...], ...] }] }, every point in the object's own frame -> { objects: [{ id, drawn, points: [[d, ...], ...],
 * columns: [top | null], solids: [g] }] }: d the signed distance of each point from the drawn surface (m; negative inside
 * a drawn part), top the drawn surface each column's point rests on (the highest under it; the top of the part it is
 * inside), g the gap of each list of closed solids (corners v, triangles t) from the drawn parts (the least distance
 * between their surfaces; minus the depth where one is in the other). drawn false (and no numbers) when the stage
 * draws nothing of the object now.
 */
export function contactGaps() {
	const measure = (args = {}) => {
		const objects = Array.isArray(args.objects) ? args.objects : [];
		return measureKernel("measure.gaps", { objects }) ?? { objects: objects.map(entry => ({ id: entry?.id, drawn: false })) };
	};
	// drawn: true answers once the page has drawn its next frames (tops.js drawn): a change just made is measured as drawn
	return (args = {}) => (args?.drawn === true ? drawn().then(() => measure(args)) : measure(args));
}
