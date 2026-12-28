import { Raycaster, Vector2, Vector3 } from "three";
import { pointerNdc } from "../surface-pick.js";
import { guideShapes } from "./guide-shapes.js";
import { anchorOf, carried } from "./stroke-anchor.js";
import { evenLine, strokeCurve } from "./stroke-curve.js";
import { strokeField } from "./stroke-field.js";
import { sight } from "./stroke-runs.js";

const STEP_PX = 8;
const LIVE_ROUNDS = 3, DONE_ROUNDS = 8;

/** How the picture that is drawn on is seen: a line of sight for a place on the page, and the place of a point in space. */
export function pictureOf(camera, canvas, pane, shotAspect) {
	const caster = new Raycaster(), at = new Vector2(), p = new Vector3(), bounds = canvas.getBoundingClientRect();
	const ndc = (x, y) => pointerNdc({ clientX: x, clientY: y }, camera, canvas, pane, shotAspect);
	const zero = ndc(bounds.left, bounds.top), one = ndc(bounds.right, bounds.bottom);
	if (!zero || !one) return null;
	const still = camera.clone(); // the camera may move on while the hand draws
	still.updateMatrixWorld();
	return {
		eye: still.position,
		ray({ x, y }) {
			const place = ndc(x, y);
			caster.setFromCamera(at.set(place.x, place.y), still);
			return { origin: caster.ray.origin.clone(), dir: caster.ray.direction.clone() };
		},
		place(point) {
			p.fromArray(point).project(still);
			if (p.z > 1) return null;
			return { x: bounds.left + (p.x - zero.x) / (one.x - zero.x) * bounds.width, y: bounds.top + (p.y - zero.y) / (one.y - zero.y) * bounds.height };
		},
	};
}

/** The line of a hand without its trembling; both ends stay. */
export function calmed(pixels) {
	let line = pixels;
	for (let round = 0; round < 4; round++) line = line.map((p, i) => {
		const a = line[i - 1], b = line[i + 1];
		return a && b ? { x: (a.x + 2 * p.x + b.x) / 4, y: (a.y + 2 * p.y + b.y) / 4 } : p;
	});
	return line;
}

/** A stroke while it is drawn. */
export function beginStroke(scene, picture, start) {
	const field = strokeField(guideShapes(scene, picture.eye));
	const pixels = [], sights = [], missed = [], picks = new Map();
	let hand = start, line = null;

	function put(pixel, ignore) {
		pixels.push(pixel);
		missed.push(ignore);
		sights.push(sight(field, picture.ray(pixel), ignore));
	}
	/** `ignore`: this part of the line goes by nothing it passes. */
	function move(to, ignore = false) {
		hand = { x: (hand.x + to.x) / 2, y: (hand.y + to.y) / 2 }; // takes the shake out
		return reach(hand, ignore);
	}
	function reach(to, ignore) {
		let from = pixels.at(-1), gap = Math.hypot(to.x - from.x, to.y - from.y), grown = false;
		for (; gap >= STEP_PX; gap -= STEP_PX, grown = true) {
			from = { x: from.x + (to.x - from.x) * STEP_PX / gap, y: from.y + (to.y - from.y) * STEP_PX / gap };
			put(from, ignore);
		}
		return grown;
	}
	/** Takes out what the hand trembled. What was picked while drawing stays with the thing it was picked for. */
	function calm() {
		calmed(pixels).forEach((pixel, i) => {
			if (Math.hypot(pixel.x - pixels[i].x, pixel.y - pixels[i].y) < 0.05) return;
			pixels[i] = pixel;
			sights[i] = sight(field, picture.ray(pixel), missed[i]);
		});
		if (!picks.size) return;
		const now = strokeCurve(field, pixels, picture.ray, sights)?.stops.map(({ run }) => run.start) ?? [], kept = [...picks];
		picks.clear();
		for (const [start, index] of kept) if (now.length) picks.set(now.reduce((best, at) => Math.abs(at - start) < Math.abs(best - start) ? at : best), index);
	}
	/** The hand never ends quite where the other line was, and on the ground a few pixels are a long way. So the ends are led there. */
	function meet([from, to]) {
		if (Math.hypot(to.x - pixels.at(-1).x, to.y - pixels.at(-1).y) > 2) put({ ...pixels.at(-1) }, false);
		const last = pixels.length - 1, reached = Math.min(12, last / 2), first = pixels[0], end = pixels[last];
		const lead = [[from.x - first.x, from.y - first.y], [to.x - end.x, to.y - end.y]];
		for (let i = 0; i <= last; i++) {
			const share = [Math.max(0, 1 - i / reached), Math.max(0, 1 - (last - i) / reached)];
			if (!share[0] && !share[1]) continue;
			pixels[i] = { x: pixels[i].x + share[0] * lead[0][0] + share[1] * lead[1][0], y: pixels[i].y + share[0] * lead[0][1] + share[1] * lead[1][1] };
			sights[i] = sight(field, picture.ray(pixels[i]));
		}
	}
	/** Past nothing the line lies on the ground or the wall behind it. Towards the horizon it stays where it was. `ends` as in
	 * stroke-curve.js. */
	function lying(ends) {
		const near = sights.find(({ end }) => Number.isFinite(end))?.end, far = near ? Math.max(30, near * 2.5) : 5;
		const depths = sights.map(({ end }) => Math.min(end, far)), last = depths.length - 1;
		const [from, to] = ends ? [ends[0] - depths[0], ends[1] - depths[last]] : [0, 0];
		return sights.map(({ ray, end }, i) => ray.origin.clone().addScaledVector(ray.dir, Math.min(end, depths[i] + from + (to - from) * i / last)));
	}
	function read(rounds, ends) {
		if (pixels.length < 2) return null;
		const curve = strokeCurve(field, pixels, picture.ray, sights), led = curve?.line(picks, { rounds, ends });
		line = led ? { curve, ...led } : { curve: null, points: lying(ends), chosen: [], closed: false };
		return line;
	}
	put(start, false);
	return {
		pixels, move,
		get line() { return line; },
		live: () => read(LIVE_ROUNDS),
		/** `over`: the part of another stroke that this one takes the place of. */
		done(to, over = null) {
			reach(to, false);
			calm();
			if (over) meet(over.places);
			const line = read(DONE_ROUNDS, over?.ends);
			return line && { ...line, on: line.curve && !over ? anchorOf(field, line.curve, line.points, line.closed) : null };
		},
		/** The last thing that was passed: one place deeper or nearer. Only so until the hand goes on. */
		turn(by) {
			const stop = line?.curve?.stops.at(-1);
			if (!stop) return false;
			const now = picks.get(stop.run.start) ?? line.chosen.find(({ start }) => start === stop.run.start)?.index ?? 0;
			picks.set(stop.run.start, Math.max(0, Math.min(stop.segments.length - 1, now + by)));
			return true;
		},
	};
}

const plain = (points, closed) => evenLine(points, closed).map((point) => point.toArray().map((value) => Math.round(value * 1e4) / 1e4));

// How the strokes of this visit were found, so that a click can turn a part of one over. After a reload, or on a stroke that
// was put together from two, only the line itself is known.
const known = new Map();
export const remember = (id, line) => { if (id && line.curve) known.set(id, line); };
export const pointsOf = (line) => plain(line.path ?? line.points, line.closed);

const nearestTo = (at, places) => places.reduce((best, place, i) => {
	const off = place ? Math.hypot(place.x - at.x, place.y - at.y) : Infinity;
	return off < best.off ? { off, i } : best;
}, { off: Infinity, i: -1 });

const TOUCH_PX = 12;

/** A click on a stroke, or on what covers it: the part there goes past its thing the next way. { id, line } or null, the line
 * being where it was drawn. */
export function turnedOver(strokes, picture, at) {
	const touched = strokes.map((stroke) => ({ stroke, ...nearestTo(at, stroke.points.map(picture.place)) })).filter(({ off }) => off <= TOUCH_PX).sort((a, b) => a.off - b.off);
	for (const { stroke: { id, moved } } of touched) {
		const line = known.get(id);
		if (!line) continue;
		const { i } = nearestTo(at, line.points.map((p) => picture.place(moved ? carried(moved, p.toArray()) : p.toArray())));
		const away = ({ run }) => Math.max(run.start - i, i - run.end, 0);
		const stop = [...line.curve.stops].sort((a, b) => away(a) - away(b))[0];
		if (stop.segments.length < 2) continue;
		const picks = new Map(line.chosen.map(({ start, index }) => [start, index]));
		picks.set(stop.run.start, ((picks.get(stop.run.start) ?? -1) + 1) % stop.segments.length);
		const next = line.curve.line(picks, { rounds: DONE_ROUNDS });
		return next && { id, line: { curve: line.curve, ...next } };
	}
	return null;
}

/** A stroke that starts and ends on another one is to take the place of what lies between: { stroke, from, to, ends, places } or null. */
export function overdrawn(strokes, picture, pixels, last) {
	if (pixels.length < 4 || Math.hypot(pixels[0].x - last.x, pixels[0].y - last.y) < 3 * TOUCH_PX) return null;
	for (const stroke of [...strokes].reverse()) {
		const places = stroke.points.map(picture.place), from = nearestTo(pixels[0], places), to = nearestTo(last, places);
		if (from.off > TOUCH_PX || to.off > TOUCH_PX || from.i === to.i) continue;
		const depth = (i) => picture.eye.distanceTo(new Vector3().fromArray(stroke.points[i]));
		return { stroke, from: from.i, to: to.i, ends: [depth(from.i), depth(to.i)], places: [places[from.i], places[to.i]] };
	}
	return null;
}

/** The points of `stroke` with the new line in the place of the old part. */
export function spliced({ stroke: { points }, from, to }, line) {
	const part = pointsOf(line), [first, last] = from < to ? [from, to] : [to, from];
	if (from > to) part.reverse();
	return [...points.slice(0, first), ...part, ...points.slice(last + 1)];
}
