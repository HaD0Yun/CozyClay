import { runsOf, heightsOf, sight, wound } from "./stroke-runs.js";
import { evenly, strokeGraph } from "./stroke-graph.js";
import { smoothDepths } from "./stroke-smooth.js";

const CLOSED_PX = 16;

/**
 * A stroke drawn over the picture as a line in space that goes past, over and round the things in it.
 *   pixels: [{ x, y }] at even steps, `rayAt(pixel)` its line of sight.
 * Null when the stroke meets nothing to go by. Otherwise `line(picks)` gives { points, chosen }; `stops` lists what it passes,
 * each with its segments, and a `picks` map says which segment to take where a run starts.
 */
export function strokeCurve(field, pixels, rayAt, sights = pixels.map((pixel) => sight(field, rayAt(pixel)))) {
	if (!sights.some(({ hits }) => hits.length)) return null;
	const middle = (a, b) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
	const between = (a, b) => sight(field, rayAt(middle(pixels[sights.indexOf(a)], pixels[sights.indexOf(b)])));
	const first = pixels[0], last = pixels.at(-1), closed = pixels.length > 12 && Math.hypot(first.x - last.x, first.y - last.y) < CLOSED_PX;
	const runs = wound(field, sights, runsOf(field, sights, between), closed), heights = heightsOf(sights, runs, field.lift), graph = strokeGraph(field, sights, pixels, runs, heights);
	if (!graph.stops.length) return null;
	const over = new Set(runs.filter((run) => run.on).flatMap((run) => Array.from({ length: run.end - run.start + 1 }, (_, k) => run.start + k)));

	/** `ends`: how deep the line has to start and to end, when it takes the place of a part of another. */
	function line(picks, { rounds, ends = null } = {}) {
		const way = graph.solve(ends ? fitting(ends) : picks, closed && !ends);
		if (!way) return null;
		const last = way.points.length - 1, [from, to] = ends ? [ends[0] - way.points[0].t, ends[1] - way.points[last].t] : [0, 0];
		const rows = way.points.map(({ i, t, lies, hoop }, k) => ({ ray: sights[i].ray, end: sights[i].end, t: t + from + (to - from) * k / (last || 1), h: hoop ? 0 : heights[i], on: over.has(i), touching: !hoop && over.has(i) && heights[i] < field.lift * 1.5, lies: lies || hoop }));
		return { points: smoothDepths(field, rows, { closed: closed && !ends, held: !!ends, rounds }), chosen: way.chosen, closed: closed && !ends };
	}
	/** The way past the first and the last thing that lies nearest to where the ends are. */
	function fitting([from, to]) {
		const nearest = (segments, depth) => segments.reduce((best, { points }, k) => { const off = Math.abs(points[0].t - depth); return off < best.off ? { off, k } : best; }, { off: Infinity, k: 0 }).k;
		const first = graph.stops[0], last = graph.stops.at(-1);
		return new Map([[last.run.start, nearest(last.segments, to)], [first.run.start, nearest(first.segments, from)]]);
	}
	return { stops: graph.stops, line, runs, sights };
}

/** The points of a finished line at even steps in space, no more than `most`. */
export function evenLine(points, closed, most = 400) {
	const all = closed ? [...points, points[0]] : points;
	let length = 0, least = Infinity;
	for (let i = 1; i < all.length; i++) {
		const step = all[i].distanceTo(all[i - 1]);
		length += step;
		if (step > 1e-4) least = Math.min(least, step);
	}
	return evenly(all, Math.max(least, length / most, 1e-3));
}
