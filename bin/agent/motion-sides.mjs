// Facts of a motion the Studio model would otherwise work out by thought (rule 4), computed from the clip:
//   sidesOf(clip, prop, rows)  per contact row of one prop (src/lowvis/studio/contacts.js contactsOf), the world side of
//                              the prop the body part meets (top, under, or the face toward +x, -x, +z or -z of the
//                              world) and where that body's hips are from the prop's middle (world direction and metres),
//                              read on every frame of the row: a side or direction that changes over the row is listed in
//                              the order it first shows, the distance as its least and most. The side is the face of the
//                              prop's box nearest the row's place (the place `contacts` tells), as that face looks in the
//                              world on each frame
//   sideLine(label, sides)     one line of them for the agent, at most ROWS rows
//   travelsOf(clip)            the floor region each body crosses: [{ id, x: [min, max], z: [min, max] }] (metres)
// Only geometry and ids: no object kinds or names.
import { INDEX as J, qRotate } from "../../src/lowvis/rig17.js";
import { frameOf } from "../../src/lowvis/studio/contacts.js";

const NJ = 17, ROWS = 6;
const r2 = v => Math.round(v * 100) / 100 + 0;
/** The world axis a horizontal direction points along most: +x, -x, +z or -z. */
const compass = (x, z) => (Math.abs(x) >= Math.abs(z) ? (x >= 0 ? "+x" : "-x") : (z >= 0 ? "+z" : "-z"));
/** The world side a face's outward normal looks toward most: top, under, or a compass axis. */
const sideOf = ([x, y, z]) => (Math.abs(y) >= Math.max(Math.abs(x), Math.abs(z)) ? (y > 0 ? "top" : "under") : compass(x, z));

/** The outward normal, in the prop's own frame, of the face of its box [w, h, d] (standing on y = 0 there) that a local
 * point is farthest outside of, or nearest to from inside. */
function normalOf([x, y, z], [w, h, d]) {
	const faces = [[Math.abs(x) - w / 2, [Math.sign(x) || 1, 0, 0]], [y - h, [0, 1, 0]], [-y, [0, -1, 0]], [Math.abs(z) - d / 2, [0, 0, Math.sign(z) || 1]]];
	return faces.reduce((best, face) => (face[0] > best[0] ? face : best))[1];
}

export function sidesOf(clip, prop, rows) {
	const size = prop.shape === "sphere" ? [prop.size[0], prop.size[0], prop.size[0]] : prop.size;
	return rows.filter(row => !row.free && !row.drawn).map(row => {
		const normal = normalOf(row.at, size), body = clip.characters.find(c => c.id === row.who);
		const sides = new Set(), from = new Set(), m = [Infinity, -Infinity];
		for (const f of row.frames) {
			sides.add(sideOf(qRotate(frameOf(prop, f).q, normal)));
			if (!body) continue;
			// from the prop's middle (its box's centre, which a tipped prop's underside is not under)
			const k = (f * NJ + J.Hips) * 3, c = prop.pos.length > 3 ? f * 3 : 0, hips = [body.pos[k] - prop.pos[c], body.pos[k + 2] - prop.pos[c + 2]], far = Math.hypot(...hips);
			from.add(compass(...hips)); m[0] = Math.min(m[0], far); m[1] = Math.max(m[1], far);
		}
		return { who: row.who, part: row.part, sides: [...sides], ...(from.size ? { from: [...from], m: m.map(r2) } : {}), span: row.from === row.to ? `f${row.from}` : `f${row.from}-${row.to}` };
	});
}

/** One line: per row the body part, the world side of the object it meets, and where the body's hips are from its middle. */
export function sideLine(label, sides) {
	const text = s => `${s.who} ${s.part} ${s.sides.map(side => (side === "top" || side === "under" ? side : `${side} face`)).join(" then ")}${s.from ? `, hips ${s.from.join(" then ")} ${s.m[0] === s.m[1] ? s.m[0] : s.m.join("-")} m` : ""} ${s.span}`;
	return `${label}, world sides met: ${[...sides.slice(0, ROWS).map(text), ...(sides.length > ROWS ? [`${sides.length - ROWS} more`] : [])].join("; ")}`;
}

export function travelsOf(clip) {
	return (clip?.characters ?? []).flatMap(figure => {
		const x = [Infinity, -Infinity], z = [Infinity, -Infinity];
		for (let k = 0; k + 2 < (figure.pos?.length ?? 0); k += 3) { x[0] = Math.min(x[0], figure.pos[k]); x[1] = Math.max(x[1], figure.pos[k]); z[0] = Math.min(z[0], figure.pos[k + 2]); z[1] = Math.max(z[1], figure.pos[k + 2]); }
		return Number.isFinite(x[0]) ? [{ id: figure.id, x: x.map(r2), z: z.map(r2) }] : [];
	});
}
