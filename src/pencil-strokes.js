const isPoint = point => Array.isArray(point) && point.length === 3 && point.every(Number.isFinite);

const isOn = on => Array.isArray(on?.at) && typeof on.at[0] === "string" && on.at.slice(1).every(step => Number.isInteger(step) && step >= 0)
	&& Array.isArray(on.rest) && on.rest.length === 16 && on.rest.every(Number.isFinite);

/** The usable strokes of a scene: { id, color, points: [[x, y, z], ...] }, each ID once, and `on` for one that is carried
 * along (stroke-anchor.js). */
export function cleanStrokes(raw) {
	if (!Array.isArray(raw)) return [];
	const ids = new Set();
	return raw.filter(stroke => {
		const fine = typeof stroke?.id === "string" && stroke.id && !ids.has(stroke.id) && typeof stroke.color === "string" && stroke.color.trim()
			&& Array.isArray(stroke.points) && stroke.points.length >= 2 && stroke.points.every(isPoint);
		if (fine) ids.add(stroke.id);
		return fine;
	}).map(({ id, color, points, on }) => ({ id, color, points: points.map(point => [...point]), ...(isOn(on) ? { on: { at: [...on.at], rest: [...on.rest] } } : {}) }));
}
