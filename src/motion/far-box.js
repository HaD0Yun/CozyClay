// The quick test detectPenetrations (fix-collisions.js) runs before its search of a capsule against a box blocker.

// Metres: a pair is skipped only when it is clearly past the gap, never when rounding could bring it to it.
const MARGIN = 1e-6;

/** The distance from `point` to the segment p-q. */
function segmentPointDistance(p, q, point) {
	const dx = q.x - p.x, dy = q.y - p.y, dz = q.z - p.z, length = dx * dx + dy * dy + dz * dz;
	const t = length > 0 ? Math.max(0, Math.min(1, ((point.x - p.x) * dx + (point.y - p.y) * dy + (point.z - p.z) * dz) / length)) : 0;
	return Math.hypot(p.x + t * dx - point.x, p.y + t * dy - point.y, p.z + t * dz - point.z);
}

/** True when the axis of `capsule` ({ a, b }) stays further than `gap` (>= 0) from the surface of every box whose points
 * all lie within `reach` of `center`: the axis is then outside such a box, at least (axis to centre) - reach from it. */
export function farFromBox(capsule, center, reach, gap) {
	return segmentPointDistance(capsule.a, capsule.b, center) - reach > gap + MARGIN;
}
