// An object's path as the timeline shows it: how high it goes and how fast, in the terms of the camera's ride.
import { craneHeightAt } from "./camera-follow.js";
import { MAX_PATH_POINTS, pathMarkFractions, pathMetrics, pathPointAtFraction, translateObjectPath } from "./object-path.js";

const SHAPED_BY = 24; // so many stretches are enough for eight dots' worth of rises

/** The height at each dot, the ends included: `[{ t, height }]`, `t` the share of the way. */
export function pathHeights(path) {
	return pathMarkFractions(path).map((t) => ({ t, height: pathPointAtFraction(path, t).y }));
}

/** The path with these heights at its dots and an even rise between them, as the camera's rail has. On the floor it stays
 * where it is: a long straight stretch only gets points of its own to be lifted by. */
export function pathWithHeights(path, heights) {
	const { cumulative, length } = pathMetrics(path);
	if (!(length > 0)) return path;
	const at = path.points.map((point) => ({ point, t: nearestShare(path, cumulative, length, point) }));
	at[0].t = 0;
	at[at.length - 1].t = 1;
	const level = heights.every(({ height }) => Math.abs(height - heights[0].height) < 1e-6);
	if (!level) {
		for (let i = 1; i < SHAPED_BY && at.length < MAX_PATH_POINTS; i++) {
			const t = i / SHAPED_BY;
			if (at.every((row) => Math.abs(row.t - t) > 0.6 / SHAPED_BY)) at.push({ point: pathPointAtFraction(path, t), t });
		}
		at.sort((a, b) => a.t - b.t);
	}
	return { ...path, points: at.map(({ point, t }) => ({ x: point.x, y: Math.max(0, level ? heights[0].height : craneHeightAt({ points: heights }, t)), z: point.z })) };
}

const curves = new WeakMap();
/** Which share of the way an authored point lies at. The travelled curve goes through every one of them, in order. */
function nearestShare(path, cumulative, length, point) {
	let shares = curves.get(path.points);
	if (!shares) {
		shares = new Map();
		let from = 0;
		for (const authored of path.points) {
			let best = { d: Infinity, i: from };
			for (let i = from; i < cumulative.length; i++) {
				const here = pathPointAtFraction(path, cumulative[i] / length), d = Math.hypot(here.x - authored.x, here.y - authored.y, here.z - authored.z);
				if (d < best.d) best = { d, i };
				if (d < 1e-6) break;
			}
			from = best.i;
			shares.set(authored, cumulative[best.i] / length);
		}
		curves.set(path.points, shares);
	}
	return shares.get(point);
}

/** The whole path higher or lower, never under the floor. */
export function liftPath(path, by) {
	const least = Math.min(...path.points.map(({ y }) => y));
	return translateObjectPath(path, { x: 0, y: Math.max(by, -least), z: 0 });
}

/** `{ length, speed, window }`: metres, metres a second on average, and the share of the film the way takes. */
export function pathPace(path, frameCount, fps) {
	const { length } = pathMetrics(path), whole = Math.max(1, frameCount - 1) / Math.max(1, fps), fill = length / whole;
	const speed = path.speed > 0 ? path.speed : fill;
	return { length, speed, window: Math.min(1, fill / speed) };
}

/** The path at that speed: a faster one arrives earlier, a slower one takes at most the whole film. */
export function pathAtSpeed(path, frameCount, fps, speed) {
	const fill = pathMetrics(path).length / (Math.max(1, frameCount - 1) / Math.max(1, fps));
	return { ...path, speed: speed <= fill * 1.001 && !path.loop ? 0 : speed };
}
