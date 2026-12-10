/**
 * The build report object.sculpt answers with: a few gross geometry errors an
 * agent can fix before it spends a render. Every test runs on boxes (each
 * drawn part's declared size, repeat copies included), so it is approximate:
 *
 *   floating  the part's box keeps more than GAP from every other part's box
 *   hidden    every corner of the part sits inside another part's box, shrunk
 *             for round shapes so a blob does not swallow what pokes out of it
 *   below     the part reaches more than GAP under the floor (y = 0)
 *
 * Subtract and intersect cutters only take away, so they are neither tested
 * nor containers; a union part adds its solid and is tested like a drawn part,
 * in its parent's look.
 * Pure: no three.js.
 */
import { drawnPartBox, expandSculptParts, SCULPT_MIRROR_SUFFIX } from "./sculpt-recipe.js";
import { applyMatrix, invertRigid, multiply } from "./sculpt-matrix.js";
import { repeatCopies } from "./sculpt-repeat.js";
import { SCULPT_SHAPE_SPECS } from "./sculpt-shapes.js";
import { MATERIAL_LOOKS } from "./kernel/doc-store.js";
import { cutsAway } from "./sculpt-cutters.js";

const GAP = 0.01;

/** The parts that hold volume: drawn parts and union parts, a union part in its parent's look (its faces wear it). */
function solids(parts) {
	const byId = new Map(parts.map((part) => [part.id, part]));
	return parts.filter((part) => !cutsAway(part)).map((part) => {
		if (part.op !== "union") return part;
		const parent = byId.get(part.parent);
		return { ...part, material: parent?.material, finish: parent?.finish };
	});
}
/** Centimetres are enough to spot a gross error, and keep the line short. */
const cm = (value) => Math.round(value * 100) / 100 || 0;
const MAX_IDS = 5;
const MAX_LENGTH = 400;
/** How much of a shape's box counts as solid inside: a box is full, a round shape is not. */
const SOLID = { box: 1, extrude: 0.9, cylinder: 0.7, blob: 0.7, lathe: 0.7, loft: 0.75, convex: 0.6 };

const corners = (part) => {
	const [sx, sy, sz] = part.size.map((value) => value / 2);
	const out = [];
	for (const x of [-sx, sx]) for (const y of [-sy, sy]) for (const z of [-sz, sz]) out.push([x, y, z]);
	return out;
};

const near = (a, b) => [0, 1, 2].every((axis) => a.min[axis] <= b.max[axis] + GAP && b.min[axis] <= a.max[axis] + GAP);

/** Whether every copy of `part` sits inside `other`'s solid box (other is one copy). */
function inside(part, other) {
	const solid = SOLID[other.shape];
	if (!solid || other.repeat || part === other) return false;
	const toOther = invertRigid(other.matrix);
	const limit = other.size.map((value) => (value / 2) * solid);
	return repeatCopies(part).every((copy) => {
		const matrix = multiply(toOther, multiply(part.matrix, copy));
		return corners(part).every((corner) => applyMatrix(matrix, corner).every((value, axis) => Math.abs(value) <= limit[axis]));
	});
}

/** Flagged ids, a mirrored copy folded into its source when both are flagged. */
function list(ids) {
	const set = new Set(ids);
	const shown = ids.filter((id) => !(id.endsWith(SCULPT_MIRROR_SUFFIX) && set.has(id.slice(0, -SCULPT_MIRROR_SUFFIX.length))));
	const more = shown.length - MAX_IDS;
	return shown.slice(0, MAX_IDS).join(", ") + (more > 0 ? ` +${more} more` : "");
}

/** One short line on the recipe's gross errors, flags first, at most `limit` characters (a receipt summary holds 240 in all). */
export function sculptBuildReport(recipe, limit = MAX_LENGTH) {
	const drawn = solids(expandSculptParts(recipe));
	const boxes = drawn.map(drawnPartBox);
	const min = [0, 1, 2].map((axis) => cm(Math.min(...boxes.map((box) => box.min[axis]))));
	const max = [0, 1, 2].map((axis) => cm(Math.max(...boxes.map((box) => box.max[axis]))));
	const span = ["x", "y", "z"].map((axis, i) => `${axis} ${min[i]}..${max[i]}`).join(", ");
	const floating = drawn.length < 2 ? [] : drawn.filter((_, i) => !boxes.some((box, j) => j !== i && near(boxes[i], box))).map((part) => part.id);
	const hidden = drawn.filter((part) => drawn.some((other) => inside(part, other))).map((part) => part.id);
	const below = drawn.filter((_, i) => boxes[i].min[1] < -GAP).map((part) => part.id);
	const flags = [["floating (touch nothing)", floating], ["hidden inside another part", hidden], ["below the floor", below]].filter(([, ids]) => ids.length);
	// The whole prop off the floor: its lowest point is the base the object stands on, so a gap there floats in every shot.
	const lifted = min[1] > GAP ? `lowest point is ${min[1]} m above the base (y 0): lower the parts so it stands` : "";
	const listed = flags.map(([label, ids]) => `${label}: ${list(ids)}`).concat(lifted || []).join("; ");
	const verdict = listed || "no floating, hidden or below-floor parts";
	const flagged = `Box check: ${verdict}.`, text = `${flagged} Spans ${span} m.`;
	if (text.length <= limit) return text;
	return flagged.length <= limit ? flagged : `${flagged.slice(0, Math.max(0, limit - 1))}…`;
}

/*
 * The surface check, said after the box check only where it applies (no line otherwise):
 *
 *   see-through  the parts drawn with light through them (a material preset with transmission: the viewport draws it
 *                transmissive, a flat look as a faint pane) and, from each axis (front-back, left-right, top), the
 *                share of the object's outline where a sight line crosses see-through parts and no other drawn part.
 *                On boxes, like the box check: each part's declared box per copy, a shape's own hole left open, a
 *                cutter taking its box from its parent; scatters block nothing (their items leave gaps).
 *   plates       each part whose thinnest side is at most PLATE of its next one: its tilt from level and where its
 *                upper face looks in the object's frame (front +z, left +x), largest face first.
 */
const PLATE = 0.2; // a box of sides a >= b >= t with t <= b / 5 has at least 5/7 of its surface on its two big faces
const GRID = 48, MAX_SEE = 3, MAX_PLATES = 4, SURFACE_LENGTH = 279;
const VIEWS = [["front-back", 2], ["left-right", 0], ["top", 1]];
const HEADINGS = ["front", "front-left", "left", "back-left", "back", "back-right", "right", "front-right"];
const DEG = 180 / Math.PI;
const seeThrough = (part) => Object.hasOwn(MATERIAL_LOOKS, part.material ?? "") && MATERIAL_LOOKS[part.material].physical?.transmission > 0;
const linear = (m, [x, y, z]) => [0, 1, 2].map((r) => m[r] * x + m[4 + r] * y + m[8 + r] * z);

/** The inverse of an affine matrix (rotation and uniform scale, as a repeat copy's jitter makes). */
function invertAffine(m) {
	const [a, b, c, d, e, f, g, h, i] = [m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]];
	const det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
	const r = [(e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det, (f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det, (d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det];
	const out = [r[0], r[3], r[6], 0, r[1], r[4], r[7], 0, r[2], r[5], r[8], 0, 0, 0, 0, 1];
	const t = linear(out, [m[12], m[13], m[14]]);
	return Object.assign(out, { 12: -t[0], 13: -t[1], 14: -t[2] });
}

/** The line o + t d inside |local[axis]| <= half[axis] for the given axes, as [t0, t1], or null. */
function slab(o, d, half, axes) {
	let lo = -Infinity, hi = Infinity;
	for (const axis of axes) {
		if (Math.abs(d[axis]) < 1e-12) { if (Math.abs(o[axis]) > half[axis]) return null; continue; }
		const a = (-half[axis] - o[axis]) / d[axis], b = (half[axis] - o[axis]) / d[axis];
		lo = Math.max(lo, Math.min(a, b));
		hi = Math.min(hi, Math.max(a, b));
	}
	return hi > lo ? [lo, hi] : null;
}
const minus = (spans, cut) => (cut ? spans.flatMap(([a, b]) => [[a, Math.min(b, cut[0])], [Math.max(a, cut[1]), b]].filter(([x, y]) => y > x + 1e-9)) : spans);
const within = (spans, keep) => (keep ? spans.map(([a, b]) => [Math.max(a, keep[0]), Math.min(b, keep[1])]).filter(([x, y]) => y > x + 1e-9) : []);

/** A box (and its hole) the sight lines meet: one per drawn copy, in the object frame. */
function solid(part, matrix) {
	const inverse = invertAffine(matrix), corners = SCULPT_SHAPE_SPECS[part.shape]?.hole?.(part);
	// the hole's own box, wherever it sits on the face (an extrude's hole need not be centred)
	const hole = corners && [0, 1].map((axis) => [Math.min(...corners.map((corner) => corner[axis])), Math.max(...corners.map((corner) => corner[axis]))]);
	const half = part.size.map((value) => value / 2), holeHalf = hole?.map(([a, b]) => (b - a) / 2), holeMid = hole?.map(([a, b]) => (a + b) / 2);
	return (o, d) => {
		const lo = applyMatrix(inverse, o), ld = linear(inverse, d), box = slab(lo, ld, half, [0, 1, 2]);
		return box ? minus([box], hole && slab([lo[0] - holeMid[0], lo[1] - holeMid[1], lo[2]], ld, holeHalf, [0, 1])) : [];
	};
}

/** { share per view, the see-through ids seen alone ranked by cells } on a GRID x GRID sampling of each view. */
function sightLines(drawn, cutters) {
	const bodies = drawn.filter((part) => part.shape !== "scatter").map((part) => {
		// a union part is cut by the cutters its parent takes after it, as the parent's mesh is
		const cuts = cutters.filter((cutter) => (part.op === "union" ? cutter.parent === part.parent && cutter.at > part.at : cutter.parent === part.id)).map((cutter) => ({ op: cutter.op, span: solid(cutter, cutter.matrix) }));
		const copies = repeatCopies(part).map((copy) => solid(part, multiply(part.matrix, copy)));
		// a cutter with a hole of its own meets a line in up to two pieces: every piece cuts
		const cut = (left, { op, span }, o, d) => (op === "intersect" ? span(o, d).flatMap((piece) => within(left, piece)) : span(o, d).reduce(minus, left));
		const spans = (o, d) => copies.some((copy) => cuts.reduce((left, row) => cut(left, row, o, d), copy(o, d)).length);
		return { id: part.id, clear: seeThrough(part), box: drawnPartBox(part), spans };
	});
	const min = [0, 1, 2].map((axis) => Math.min(...bodies.map((body) => body.box.min[axis])));
	const max = [0, 1, 2].map((axis) => Math.max(...bodies.map((body) => body.box.max[axis])));
	const via = new Map();
	const shares = VIEWS.map(([name, along]) => {
		const [u, v] = [0, 1, 2].filter((axis) => axis !== along), cell = bodies.length ? Math.max(max[u] - min[u], max[v] - min[v]) / GRID : 0;
		const d = [0, 0, 0];
		d[along] = 1;
		let outline = 0, alone = 0;
		for (let i = 0; cell > 0 && i < Math.ceil((max[u] - min[u]) / cell - 1e-9); i++) for (let j = 0; j < Math.ceil((max[v] - min[v]) / cell - 1e-9); j++) {
			const o = [0, 0, 0];
			o[u] = min[u] + (i + 0.5) * cell;
			o[v] = min[v] + (j + 0.5) * cell;
			const met = bodies.filter((body) => body.box.min[u] <= o[u] && o[u] <= body.box.max[u] && body.box.min[v] <= o[v] && o[v] <= body.box.max[v] && body.spans(o, d));
			if (!met.length) continue;
			outline++;
			if (met.some((body) => !body.clear)) continue;
			alone++;
			for (const body of met) via.set(body.id, (via.get(body.id) ?? 0) + 1);
		}
		return [name, outline ? alone / outline : 0];
	});
	return { shares, via: [...via].sort((a, b) => b[1] - a[1]).map(([id]) => id) };
}

const percent = (share) => (share > 0 && share < 0.005 ? "<1%" : `${Math.round(share * 100)}%`);

/** A plate's tilt from level and where its upper face looks, per drawn copy; null for a part that is not thin. */
function plateOf(part) {
	const order = [0, 1, 2].sort((a, b) => part.size[a] - part.size[b]), thin = order[0];
	if (part.shape === "scatter" || part.size[thin] > PLATE * part.size[order[1]]) return null;
	const said = new Set(), tilts = [];
	for (const copy of repeatCopies(part)) {
		const m = multiply(part.matrix, copy), n = [m[thin * 4], m[thin * 4 + 1], m[thin * 4 + 2]], length = Math.hypot(...n) || 1;
		const up = n.map((value) => (value / length) * (n[1] < 0 ? -1 : 1)), tilt = Math.round(Math.acos(Math.min(1, up[1])) * DEG);
		const k = (((Math.round((Math.atan2(up[0], up[2]) * DEG) / 45)) % 8) + 8) % 8;
		// upright: both faces are level-facing, named as one pair whatever the sign of the normal
		said.add(tilt === 0 ? "0° up" : tilt === 90 ? `90° ${HEADINGS[k % 4]}/${HEADINGS[(k % 4) + 4]}` : `${tilt}° ${HEADINGS[k]}`);
		tilts.push(tilt);
	}
	const low = Math.min(...tilts), high = Math.max(...tilts);
	// copies that differ: by tilt, or (one tilt) only by the way they face
	const text = said.size === 1 ? [...said][0] : low === high ? `${low}° toward ${said.size} headings` : `${low}-${high}° varies`;
	return { id: part.id, area: part.size[order[1]] * part.size[order[2]], text };
}

/** The ids, a mirrored copy folded into its source when both are named, at most `count`, the rest counted. */
function named(ids, count) {
	const set = new Set(ids), shown = ids.filter((id) => !(id.endsWith(SCULPT_MIRROR_SUFFIX) && set.has(id.slice(0, -SCULPT_MIRROR_SUFFIX.length))));
	if (!count) return `${shown.length} ${shown.length === 1 ? "part" : "parts"}`;
	const more = shown.length - count;
	return shown.slice(0, count).join(", ") + (more > 0 ? ` +${more} more` : "");
}
// Fewer names until the check fits its limit: [see-through names, "via" names, plates named].
const FITS = [[MAX_SEE, 2, MAX_PLATES], [MAX_SEE, 2, 3], [2, 2, 3], [2, 1, 2], [1, 1, 2], [1, 1, 1], [1, 0, 1], [1, 0, 0]];

/** The surface check (see the comment above), at most `limit` characters; "" when the recipe has neither. */
export function sculptSurfaceReport(recipe, limit = SURFACE_LENGTH) {
	const parts = expandSculptParts(recipe).map((part, at) => ({ ...part, at })), drawn = solids(parts);
	const clear = drawn.filter(seeThrough).map((part) => part.id);
	const thin = drawn.map(plateOf).filter(Boolean), sources = new Set(thin.map((row) => row.id));
	const plates = thin.filter((row) => !(row.id.endsWith(SCULPT_MIRROR_SUFFIX) && sources.has(row.id.slice(0, -SCULPT_MIRROR_SUFFIX.length)))).sort((a, b) => b.area - a.area);
	if (!clear.length && !plates.length) return "";
	const sight = clear.length ? sightLines(drawn, parts.filter(cutsAway)) : null;
	const see = (count, via) => (sight ? `see-through parts ${named(clear, count)}; outline seen through them only (boxes): ${sight.shares.map(([name, share]) => `${name} ${percent(share)}`).join(", ")}${sight.via.length ? `, via ${named(sight.via, via)}` : ""}.` : "");
	const plate = (count) => {
		if (!plates.length) return "";
		const rows = plates.slice(0, count).map((row) => `${row.id} ${row.text}`), more = plates.length - rows.length;
		return `Plates (tilt from level, upper face toward): ${count ? `${rows.join(", ")}${more > 0 ? ` +${more} more` : ""}` : `${plates.length} ${plates.length === 1 ? "part" : "parts"}`}.`;
	};
	let text = "";
	for (const [s, v, p] of FITS) {
		text = `Surface check: ${[see(s, v), plate(p)].filter(Boolean).join(" ")}`;
		if (text.length <= limit) return text;
	}
	return `${text.slice(0, Math.max(0, limit - 1))}…`;
}
