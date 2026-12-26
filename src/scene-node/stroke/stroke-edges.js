import { Vector3 } from "three";

const HALVES = 6;

/**
 * The points of a line with more of them where it goes over an edge, so that it runs round the edge and not through it.
 * `sights`: the line of sight of each point; `touching`: whether the line lies on a thing there.
 */
export function roundEdges(field, points, sights, touching, closed) {
	const out = [], away = new Vector3();
	/** Between two neighbours: on what is seen there, or straight on where nothing is. */
	function between(a, b) {
		const dir = a.dir.clone().add(b.dir).normalize(), sight = { origin: a.origin, dir }, straight = (a.point.distanceTo(a.origin) + b.point.distanceTo(b.origin)) / 2;
		const seen = field.hits(sight)[0]?.t, front = seen === undefined ? null : field.offSurface(sight, seen, -1, field.lift, 0);
		// A thing far behind both of them is another one.
		const depth = front !== null && front < straight + a.point.distanceTo(b.point) ? front : straight;
		return { ...sight, point: a.origin.clone().addScaledVector(dir, depth) };
	}
	/** Off the edge the thing ends and the line leaps to what is behind, or up from there. The leap goes along the line of sight that
	 * is free of the thing, so that nothing of it shows in the picture. Only where there is none it goes by outside. */
	function past(a, b) {
		const leap = ({ origin, dir }, from) => origin.clone().addScaledVector(dir, from.point.distanceTo(from.origin));
		for (const by of [leap(b, a), leap(a, b)]) if (field.clear(a.point, by) && field.clear(by, b.point)) return void out.push(by);
		for (const side of [1, -1]) for (let k = 1; k < 16; k++) {
			const by = a.point.clone().lerp(b.point, k / 16);
			if (field.distance(by, away) > 2 * field.lift) continue;
			by.addScaledVector(away, side * field.lift);
			if (field.clear(a.point, by) && field.clear(by, b.point)) return void out.push(by);
		}
	}
	function fill(a, b, left) {
		if (field.clear(a.point, b.point)) return;
		if (!left) return void past(a, b);
		const c = between(a, b);
		fill(a, c, left - 1);
		out.push(c.point);
		fill(c, b, left - 1);
	}
	const at = (i) => ({ point: points[i], origin: sights[i].ray.origin, dir: sights[i].ray.dir });
	points.forEach((point, i) => {
		out.push(point);
		const next = i + 1 < points.length ? i + 1 : closed ? 0 : -1;
		if (next >= 0 && (touching[i] || touching[next])) fill(at(i), at(next), HALVES);
	});
	return out;
}
