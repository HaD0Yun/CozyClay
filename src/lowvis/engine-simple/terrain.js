// The tops a foot can stand on: of every prop of the scene that does not move and is not hollow, its box's top, or with
// drawn parts (parts.js) the drawn tops over the point. No prop or part has a word of its own. Rig metres (size.js
// scales them).
import { spanAt } from "./parts.js";

/** props: the engine's props (c, size, turn, parts, moves, hollow) -> (x, z, most, { skip, solid }) => the highest top
 *  over floor point [x, z] that is over the floor and no higher than `most`: { y, id }, or null. skip: a prop id left
 *  out. solid (a height): only a top whose box, or drawn part, reaches down to that height there (a roof on posts, a
 *  beam that hangs: not over the floor). null when the scene has no such prop. */
export function terrainOf(props) {
	const fixed = Object.values(props ?? {}).filter(p => p && Array.isArray(p.size) && Array.isArray(p.c) && !p.moves && !p.hollow);
	if (!fixed.length) return null;
	return (x, z, most = Infinity, { skip = null, solid = null } = {}) => {
		let best = null;
		for (const p of fixed) {
			if (p.id === skip) continue;
			const cs = Math.cos(p.turn ?? 0), sn = Math.sin(p.turn ?? 0), dx = x - p.c[0], dz = z - p.c[2], lx = dx * cs - dz * sn, lz = dx * sn + dz * cs;
			const spans = p.parts ? p.parts.map(b => spanAt(b, lx, lz)).filter(Boolean) : Math.abs(lx) <= p.size[0] / 2 && Math.abs(lz) <= p.size[2] / 2 ? [[-p.size[1] / 2, p.size[1] / 2]] : [];
			for (const [lo, hi] of spans) {
				const y = p.c[1] + hi;
				if (y > 1e-6 && y <= most + 1e-9 && (solid == null || p.c[1] + lo <= solid + 1e-9) && (!best || y > best.y)) best = { y, id: p.id };
			}
		}
		return best;
	};
}
