import { Vector3 } from "three";
import { hoop } from "./stroke-ring.js";
import { segmentsOf } from "./stroke-segments.js";

// The segments are joined through the open stretches between them. Of all the ways through, the line takes the one whose
// bend changes least: a line that has begun to turn round a thing goes on turning.

/** The sum of how much the bend changes along a polyline. It is read at even steps, so that a leap in depth counts as the
 * corners it has, and with the small stuff taken out, or the shake of the hand would outweigh the way taken. */
function unevenness(points, step) {
	const even = evenly(points, step).map((p) => p.clone());
	for (let round = 0; round < 8; round++) {
		let last = even[0].clone();
		for (let i = 1; i + 1 < even.length; i++) {
			const now = even[i].clone();
			even[i].multiplyScalar(2).add(last).add(even[i + 1]).divideScalar(4);
			last = now;
		}
	}
	let sum = 0, before = null;
	const a = new Vector3(), b = new Vector3();
	for (let i = 1; i + 1 < even.length; i++) {
		const bend = a.subVectors(even[i], even[i - 1]).angleTo(b.subVectors(even[i + 1], even[i])) / step;
		if (before !== null) sum += Math.abs(bend - before);
		before = bend;
	}
	return sum;
}

/** Points at even steps along a polyline, both ends included. */
export function evenly(points, step) {
	if (points.length < 2) return points.slice();
	const out = [points[0]];
	let rest = step, last = points[0];
	for (const point of points.slice(1)) {
		let gap = last.distanceTo(point);
		const from = last;
		const whole = gap;
		while (gap >= rest) {
			gap -= rest;
			out.push(from.clone().lerp(point, 1 - gap / whole));
			rest = step;
		}
		rest -= gap;
		last = point;
	}
	if (out.at(-1).distanceTo(points.at(-1)) > step * 0.25) out.push(points.at(-1));
	return out;
}

const CORNER = Math.PI / 3;
const OTHER_SIDE = 1e4; // more than any bend
const DOWN = 8; // metres nearer to the ground for one along the line
const FAR = 4; // times as far as the thing: towards the horizon there is no ground to lie on

/** One sharp corner in this stretch of the hand's line? Then the line goes round in an arc. */
function hasCorner(pixels, from, to) {
	let corners = 0;
	for (let i = from + 2; i + 2 <= to; i++) {
		const [a, b, c] = [pixels[i - 2], pixels[i], pixels[i + 2]];
		const turn = Math.abs(Math.atan2((b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x), (b.x - a.x) * (c.x - b.x) + (b.y - a.y) * (c.y - b.y)));
		if (turn > CORNER) { corners++; i += 3; }
	}
	return corners === 1;
}

const arc = (t) => t < 0.5 ? 0.5 - Math.sqrt(1 - (2 * t) ** 2) / 2 : 0.5 + Math.sqrt(1 - (2 * t - 2) ** 2) / 2;

export function strokeGraph(field, sights, pixels, runs, heights) {
	const n = sights.length;
	const at = (i, t) => {
		const { ray, end } = sights[i], depth = Math.min(t, end);
		return { i, t: depth, point: ray.origin.clone().addScaledVector(ray.dir, depth) };
	};
	const stops = runs.filter((run) => run.on).map((run) => ({ run, segments: segmentsOf(field, sights, run, heights).map((segment) => ({ ...segment, winds: run.winds })) })).filter((stop) => stop.segments.length);
	const step = stops.length ? Math.max(1e-4, 2 * middleStep(stops)) : 1;

	/** Beside what it does not wind round, the line lies on the ground or the wall it is seen before. From the edge of a thing it
	 * slopes down there. `edges`: the places it comes from and goes to; null when there is nothing behind it. */
	function lying(from, to, edges) {
		const points = [], gaps = [], count = to - from + 1;
		if (count < 1 || sights.slice(from, to + 1).some(({ end }) => end > FAR * edges[0].t)) return null;
		for (const edge of edges) {
			const forth = edge.i < from, start = forth ? from : to;
			let gap = sights[start].end - edge.t, before = edge.i;
			for (let i = start; i >= from && i <= to; i += forth ? 1 : -1) {
				const aside = sights[i].ray.dir.distanceTo(sights[before].ray.dir) * edge.t;
				gap = Math.sign(gap) * Math.max(0, Math.abs(gap) - DOWN * aside);
				gaps[i] = Math.max(gaps[i] ?? -Infinity, gap);
				before = i;
			}
		}
		for (let i = from; i <= to; i++) points.push({ ...at(i, Math.max(field.lift, sights[i].end - gaps[i])), lies: gaps[i] < field.lift });
		return points;
	}
	/** The open stretch from the end of one segment to the start of the next. `over` counts the points of a closed stroke on. */
	function bridge(a, b, over = 0) {
		const last = a.points.at(-1), first = b.points[0], from = last.i, to = first.i + over, count = to - from;
		// Over a gap that is shorter than what stands beside it the line goes straight on.
		const wide = count > Math.min(a.points.length, b.points.length);
		const down = wide && !over && !(a.winds && b.winds) && lying(from + 1, to - 1, [last, first]);
		if (down) return down;
		const shape = hasCorner(pixels, from, Math.min(to, n - 1)) ? arc : (t) => t;
		const between = [];
		for (let i = from + 1; i < to; i++) between.push(at(i % n, last.t + (first.t - last.t) * shape((i - from) / count)));
		return between;
	}
	/** A closed line that passes only one thing: seen from above it lies level, at the height it has there. */
	function level(segment) {
		const last = segment.points.at(-1), first = segment.points[0], count = first.i + n - last.i, out = [];
		for (let i = last.i + 1; i < first.i + n; i++) {
			const { ray: { origin, dir } } = sights[i % n], high = last.point.y + (first.point.y - last.point.y) * (i - last.i) / count;
			const t = (high - origin.y) / dir.y;
			if (!(t > 0 && t < 4 * last.t)) return bridge(segment, segment, n);
			out.push(at(i % n, t));
		}
		return out;
	}
	/** Before the first thing and after the last there is nothing to go to: the line goes on as it left, ever less so. */
	function tail({ points, winds }, direction) {
		const edge = points.at(direction > 0 ? -1 : 0), down = !winds && (direction > 0 ? lying(edge.i + 1, n - 1, [edge]) : lying(0, edge.i - 1, [edge]));
		if (down) return down;
		const near = direction > 0 ? points.slice(-4) : points.slice(0, 4).reverse(), out = [];
		let t = near.at(-1).t, slope = near.length > 1 ? (t - near[0].t) / (near.length - 1) : 0;
		for (let i = near.at(-1).i + direction; i >= 0 && i < n; i += direction) {
			slope *= 0.9;
			out.push(at(i, Math.max(field.lift, t += slope)));
		}
		return direction > 0 ? out : out.reverse();
	}
	const cost = (...parts) => unevenness(parts.flat().map((p) => p.point), step);
	const joined = (a, between, b) => cost(a.points.slice(-3), between, b.points.slice(0, 3));
	const crosses = (a, between, b) => [a.points.at(-1), ...between, b.points[0]].some((p, i, all) => i > 0 && !field.clear(all[i - 1].point, p.point));

	/** The best way through. `picks` holds the segment to take, by where its run starts. `closed`: the end meets the start. */
	function solve(picks = new Map(), closed = false) {
		if (!stops.length) return null;
		// A stroke begins in front of what it meets first. One that closes may begin anywhere: seen from above, what is lowest
		// in the picture is in front.
		const lowness = ({ run }) => pixels.slice(run.start, run.end + 1).reduce((most, { y }) => Math.max(most, y), -Infinity);
		const front = closed && sights[0].ray.dir.y < 0 ? stops.reduce((best, stop, s) => lowness(stop) > lowness(stops[best]) ? s : best, 0) : 0;
		const open = stops.map(({ run, segments }, s) => {
			const picked = picks.has(run.start) && segments[Math.max(0, Math.min(picks.get(run.start), segments.length - 1))];
			if (picked) return [picked];
			const usual = segments.filter((segment) => !segment.spare);
			return s === front || !run.winds ? [segments[0]] : usual.length ? usual : segments;
		});
		// A ring that leaves a thing on both sides goes round it: over it here means behind it there.
		const ways = closed ? stops.filter(({ run }) => !run.goesOn && !run.after) : [];
		const far = ways.length === 2 && ways[0] === stops[0] && ways[0].run.thing === ways[1].run.thing ? stops.indexOf(ways[1]) : -1;
		let best = null;
		for (const first of open[0]) {
			const layers = [new Map([[first, { sum: cost(first.points) + (closed ? 0 : cost(tail(first, -1), first.points.slice(0, 3))), from: null, between: null }]])];
			for (let s = 1; s < open.length; s++) {
				const layer = new Map();
				for (const segment of open[s]) {
					const own = cost(segment.points);
					let row = null;
					// Past a thing that stands half behind another, the line may also go straight on to what comes after.
					for (const back of stops[s - 1].run.after || stops[s].run.after ? [1, 2] : [1]) {
						for (const [before, { sum }] of layers[s - back] ?? []) {
							const between = bridge(before, segment);
							if (back === 2 && (picks.has(stops[s - 1].run.start) || crosses(before, between, segment))) continue;
							const all = sum + own + joined(before, between, segment) + (stops[s].run.goesOn && before.side !== segment.side ? OTHER_SIDE : 0) + (s === far && before.side === segment.side ? OTHER_SIDE : 0);
							if (!row || all < row.sum) row = { sum: all, from: before, between, back };
						}
					}
					if (row) layer.set(segment, row);
				}
				layers.push(layer);
			}
			for (const [last, { sum }] of layers.at(-1)) {
				const round = !closed ? null : open.length > 1 ? bridge(last, first, n) : level(first);
				const all = sum + (round ? joined(last, round, first) : cost(last.points.slice(-3), tail(last, 1)));
				if (!best || all < best.sum) best = { sum: all, last, first, layers, round };
			}
		}
		if (!best) return null;
		const ring = far >= 0 && !picks.size && hoop(field, sights, ways[0].run.thing);
		const chosen = [], parts = [];
		for (let s = best.layers.length - 1, segment = best.last; segment;) {
			const row = best.layers[s].get(segment);
			chosen.unshift({ start: stops[s].run.start, index: stops[s].segments.indexOf(segment) });
			parts.unshift(...(row.between ?? []), ...segment.points);
			segment = row.from;
			s -= row.back ?? 1;
		}
		if (ring) return { points: ring.map((t, i) => ({ ...at(i, t), hoop: true })), chosen };
		const points = best.round ? [...parts, ...best.round].sort((a, b) => a.i - b.i) : [...tail(best.first, -1), ...parts, ...tail(best.last, 1)];
		return { points, chosen };
	}
	return { stops, solve };
}

function middleStep(stops) {
	const steps = stops.flatMap(({ segments: [{ points }] }) => points.slice(1).map((p, i) => p.point.distanceTo(points[i].point))).sort((a, b) => a - b);
	return steps[steps.length >> 1] ?? 0.05;
}
