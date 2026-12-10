// The Studio's drawn-scene measures for the tests that draw their own stage in Node (the draft harness's describe tops,
// the contact gaps door test), over the only looks those tests draw: boxes, unturned in their record's frame (a cube, a
// sculpt of unturned box parts). The page measures the scene its viewport session draws with the kernel instead (crate
// cc-measure page.rs over cc-told's ports of tops.js objectTops and gaps.js contactGaps, tested there); this file is the
// tests' stand-in for it, plain box arithmetic, not product code.
//   boxesOf(row) -> [{ min, max }] in the record's own frame (base pivot and turn, without scale: metres), or null
//   objectTops(boxes, options) -> [{ y, x0, z0, x1, z1 }]
//   contactGaps(rowsOf) -> query(args): the live query contact_gaps over the records rowsOf() returns

const round = v => Math.round(v * 1000) / 1000;
/** Resolves at once: a test's scene is drawn when it is built. */
const drawn = () => Promise.resolve();

/** The boxes a record draws, in its own frame: a cube (its footprint, from its base up its height) or a sculpt whose every
 *  part is an unturned box (a part's position is its centre); scaled by the record's scale. null for any other look. */
export function boxesOf(row) {
	if (!row) return null;
	const scale = [row.scaleX ?? 1, row.scaleY ?? 1, row.scaleZ ?? 1];
	const box = (size, at) => ({ min: [0, 1, 2].map(k => (at[k] - size[k] / 2) * scale[k]), max: [0, 1, 2].map(k => (at[k] + size[k] / 2) * scale[k]) });
	if (row.renderer === "sculpt") {
		const parts = row.recipe?.parts ?? [];
		if (parts.some(part => part.shape !== "box" || part.op || part.mirror || part.repeat || part.parent || (part.rotation ?? []).some(v => v))) return null;
		return parts.map(part => box(part.size, part.position));
	}
	if (row.renderer === "cube") return [box([row.footprint.width, row.height, row.footprint.depth], [0, row.height / 2, 0])];
	return null;
}

const within = (b, x, z) => x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2];
const inside = (b, p) => [0, 1, 2].every(k => p[k] > b.min[k] && p[k] < b.max[k]);

/**
 * objectTops(boxes, { grid, band, minArea, max }) -> [{ y, x0, z0, x1, z1 }], largest first (tops.js objectTops): a grid x
 * grid lattice of rays falls straight down on the footprint of the drawn boxes; a ray's first hit is the highest top
 * over its point; the heights form bands `band` metres deep; a band is the bounding rectangle of its cells, kept when its
 * cells cover at least minArea square metres; at most max bands.
 */
export function objectTops(boxes, { grid = 9, band = 0.03, minArea = 0.02, max = 6 } = {}) {
	if (!boxes?.length) return [];
	const lo = [0, 1, 2].map(k => Math.min(...boxes.map(b => b.min[k]))), hi = [0, 1, 2].map(k => Math.max(...boxes.map(b => b.max[k])));
	const cw = (hi[0] - lo[0]) / grid, cd = (hi[2] - lo[2]) / grid, hits = [];
	for (let i = 0; i < grid; i++) for (let k = 0; k < grid; k++) {
		const x = lo[0] + (i + 0.5) * cw, z = lo[2] + (k + 0.5) * cd, tops = boxes.filter(b => within(b, x, z)).map(b => b.max[1]);
		if (tops.length) hits.push({ y: Math.max(...tops), i, k });
	}
	hits.sort((a, b) => a.y - b.y);
	const bands = [];
	for (const h of hits) {
		const last = bands.at(-1);
		if (last && h.y - last.from <= band) last.cells.push(h); else bands.push({ from: h.y, cells: [h] });
	}
	return bands.map(b => {
		const is = b.cells.map(c => c.i), ks = b.cells.map(c => c.k);
		return { y: b.cells.reduce((s, c) => s + c.y, 0) / b.cells.length, area: b.cells.length * cw * cd,
			x0: lo[0] + Math.min(...is) * cw, x1: lo[0] + (Math.max(...is) + 1) * cw, z0: lo[2] + Math.min(...ks) * cd, z1: lo[2] + (Math.max(...ks) + 1) * cd };
	}).filter(b => b.area >= minArea).sort((a, b) => b.area - a.area).slice(0, max)
		.map(b => ({ y: round(b.y), x0: round(b.x0), z0: round(b.z0), x1: round(b.x1), z1: round(b.z1) }));
}

const COLUMN = 0.05; // m: the column round a point that a surface under it is looked for in

/** Signed distance (m) from p to the boxes: to the nearest surface outside, minus the depth inside the deepest box. */
function signed(boxes, p) {
	let near = Infinity, deep = 0;
	for (const b of boxes) {
		const e = [0, 1, 2].map(k => Math.max(b.min[k] - p[k], p[k] - b.max[k]));
		const out = Math.hypot(...e.map(v => Math.max(v, 0))), depth = -Math.max(...e);
		if (depth > 0) deep = Math.max(deep, depth); else near = Math.min(near, out);
	}
	return deep > 0 ? -deep : near;
}

/** The drawn surface the point at [x, z], y up, rests on (gaps.js under): where the point is inside a box, the top of
 *  that box; else the highest face a ray straight down meets in a COLUMN round it (a box's top under the point, or its
 *  floor when the point is inside it there); null when there is none. */
function under(boxes, [x, z, y]) {
	const own = boxes.filter(b => inside(b, [x, y, z])).map(b => b.max[1]);
	if (own.length) return round(Math.max(...own));
	let top = -Infinity;
	for (const [dx, dz] of [[0, 0], [COLUMN, 0], [-COLUMN, 0], [0, COLUMN], [0, -COLUMN]]) for (const b of boxes) {
		if (!within(b, x + dx, z + dz)) continue;
		if (y >= b.max[1]) top = Math.max(top, b.max[1]);
		else if (y > b.min[1]) top = Math.max(top, b.min[1]);
	}
	return Number.isFinite(top) ? round(top) : null;
}

/**
 * The live query contact_gaps (gaps.js): args { objects: [{ id, points: [[[x, y, z], ...], ...], columns: [[x, z, y], ...]
 * }] }, every point in the object's own frame -> { objects: [{ id, drawn, points: [[d, ...], ...], columns: [top | null] }] }
 * over the shown record of that id; drawn false (and no numbers) when it draws no boxes. The gap of a closed solid
 * (`solids`) is not measured by this stand-in: asked for one, it throws.
 */
export function contactGaps(rowsOf) {
	const measure = (args = {}) => {
		const rows = rowsOf() ?? [];
		const objects = (Array.isArray(args.objects) ? args.objects : []).map(entry => {
			const boxes = boxesOf(rows.find(row => row.id === entry?.id && !row.hidden));
			if (!boxes?.length) return { id: entry?.id, drawn: false };
			if (entry.solids) throw new Error("contact_gaps: the box stand-in does not measure solids");
			return { id: entry.id, drawn: true, points: (entry.points ?? []).map(list => list.map(p => round(signed(boxes, p)))), columns: (entry.columns ?? []).map(c => under(boxes, c)) };
		});
		return { objects };
	};
	// drawn: true answers once the page has drawn its next frames (tops.js drawn): a change just made is measured as drawn
	return (args = {}) => (args?.drawn === true ? drawn().then(() => measure(args)) : measure(args));
}
