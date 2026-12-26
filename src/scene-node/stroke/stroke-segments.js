import { Vector3 } from "three";

// Over a thing a point of the stroke can lie before it, behind it, or between it and the next one. The places that belong
// together from point to point make a segment: one way past the thing. What the hand sees is always one of them, also over
// a thing with steps in it, and so is what lies behind it all.

/** The places of one line of sight, `h` away from the things, the nearest first. `spare` ones are only taken when asked for. */
function places(field, { ray, hits, end, sunk }, h) {
	const found = [], first = hits[0], last = hits.at(-1);
	const add = (t, spare = false) => {
		const point = ray.origin.clone().addScaledVector(ray.dir, t), away = new Vector3();
		field.distance(point, away);
		found.push({ t, point, away, spare, next: [], from: 0 });
	};
	const front = field.offSurface(ray, first.t, -1, h, 0);
	if (front !== null) add(front);
	found.front = found[0];
	let inside = 0;
	hits.forEach((hit, i) => {
		inside = Math.max(0, inside + (hit.enters ? 1 : -1));
		const next = hits[i + 1];
		if (!next || inside) return;
		const behind = field.offSurface(ray, hit.t, 1, h, next.t);
		if (behind === null) return;
		add(behind);
		const before = field.offSurface(ray, next.t, -1, h, behind);
		if (before !== null && before - behind > h * 0.1) add(before, true);
	});
	// Behind the last one, at the wall if that is closer. With no room at all there is no behind.
	const behind = Math.min(field.offSurface(ray, last.t, 1, h, Infinity) ?? Infinity, end);
	if (!sunk && behind > last.t && Number.isFinite(behind)) { add(behind); found.back = found.at(-1); }
	return found;
}

const MOST_WAYS = 12;

/** All the segments of a run, the nearest first: { start, end, spare, points }, a point being a place with its index `i`. */
export function segmentsOf(field, sights, run, heights) {
	const rows = [];
	for (let i = run.start; i <= run.end; i++) rows.push(places(field, sights[i], heights[i]));
	for (let k = 0; k + 1 < rows.length; k++) {
		const i = run.start + k, h = Math.max(heights[i], heights[i + 1]);
		for (const a of rows[k]) for (const b of rows[k + 1]) {
			const aside = sights[i].ray.dir.distanceTo(sights[i + 1].ray.dir) * Math.min(a.t, b.t);
			if (Math.abs(a.t - b.t) > 6 * aside + h * 0.5 || a.away.dot(b.away) < 0 || !field.clear(a.point, b.point)) continue;
			a.next.push(b);
			b.from++;
		}
	}
	const segments = [];
	const follow = (place, i, points) => {
		if (segments.length >= MOST_WAYS) return;
		const way = [...points, { ...place, i }];
		if (!place.next.length) segments.push({ start: way[0].i, end: i, spare: way.filter((p) => p.spare).length > way.length / 2, points: way });
		else for (const next of place.next) follow(next, i + 1, way);
	};
	rows.forEach((row, k) => { for (const place of row) if (!place.from) follow(place, run.start + k, []); });
	const sides = ["front", "back"].map((side) => rows.flatMap((row, k) => row[side] ? [{ ...row[side], i: run.start + k }] : [])).filter((points) => points.length)
		// Low over the ground there is no room behind a thing: a way that is there only now and then is none.
		.filter((points, side) => !side || points.length > rows.length * 0.85)
		.map((points) => ({ side: points[0].point === rows[points[0].i - run.start].front?.point ? "front" : "back", start: points[0].i, end: points.at(-1).i, spare: false, points }));
	const outer = new Set(rows.flatMap(({ front, back }) => [front?.point, back?.point]));
	const between = segments.filter(({ points }) => points.filter(({ point }) => outer.has(point)).length < points.length / 2);
	// A way past half of the thing is none, unless there is nothing longer.
	const all = [...sides, ...between], length = (s) => s.points.length, longest = Math.max(0, ...all.map(length));
	const mean = (s) => s.points.reduce((sum, p) => sum + p.t, 0) / s.points.length;
	return all.filter((s) => length(s) >= Math.min(longest, (run.end - run.start + 1) / 2)).sort((a, b) => mean(a) - mean(b));
}
