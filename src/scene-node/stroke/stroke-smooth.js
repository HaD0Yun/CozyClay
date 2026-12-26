import { Vector3 } from "three";

/**
 * The depths that follow `aims` (as closely as `weights` say) with the least bending: the smallest sum of
 * weight * (depth - aim)^2 + stiff * (second difference of the depths)^2. Five entries a row, solved in one go.
 */
function leastBent(aims, weights, stiff) {
	const n = aims.length, d = new Float64Array(n), e = new Float64Array(n), f = new Float64Array(n), x = new Float64Array(n);
	for (let i = 0; i < n; i++) {
		const ends = (i > 1) + (i > 0 && i < n - 1) * 4 + (i < n - 2);
		d[i] = weights[i] + stiff * ends;
		if (i < n - 1) e[i] = -2 * stiff * ((i > 0) + (i < n - 2));
		if (i < n - 2) f[i] = stiff;
		x[i] = weights[i] * aims[i];
	}
	for (let i = 0; i < n; i++) {
		const a = e[i] / d[i], b = f[i] / d[i];
		if (i + 1 < n) { d[i + 1] -= a * e[i]; e[i + 1] -= a * f[i]; x[i + 1] -= a * x[i]; }
		if (i + 2 < n) { d[i + 2] -= b * f[i]; x[i + 2] -= b * x[i]; }
		e[i] = a;
		f[i] = b;
	}
	for (let i = n - 1; i >= 0; i--) x[i] = x[i] / d[i] - (i + 1 < n ? e[i] * x[i + 1] : 0) - (i + 2 < n ? f[i] * x[i + 2] : 0);
	return x;
}

const STIFF = 600;
const TOUCH = 100; // what is drawn on a thing lies on it, corners and all
const LIE = 10; // and on the ground beside it
const LAP = 48; // points that a closed line runs on over its start, so that the seam does not show

/**
 * Takes the corners out of a line in space without moving it in the picture: every point slides only along its own line of
 * sight. Beside the things it is free, over one it keeps to its place, and nowhere does it come closer than it may.
 * `rows`: { ray, t, h, on, touching, lies, end }, h being the height over a thing. `held`: the ends stay where they are.
 */
export function smoothDepths(field, rows, { rounds = 6, closed = false, held = false } = {}) {
	const n = rows.length, lap = closed ? Math.min(LAP, n) : 0, all = Array.from({ length: n + 2 * lap }, (_, i) => rows[(i - lap + n) % n]);
	const point = new Vector3(), away = new Vector3(), aims = all.map(({ t }) => t), weights = all.map(({ on, touching, lies }) => touching ? TOUCH : lies ? LIE : on ? 1 : 0.02);
	if (held) weights[0] = weights[all.length - 1] = 1e6;
	let depths = aims;
	for (let round = 0; round < rounds && all.length > 4; round++) {
		depths = leastBent(aims, weights, STIFF);
		if (round === rounds - 1) break;
		for (let i = 0; i < all.length; i++) {
			const { ray, h, end } = all[i], t = Math.max(field.lift, Math.min(depths[i], end));
			let to = t;
			const least = field.lift + h * 0.6, d = field.distance(point.copy(ray.origin).addScaledVector(ray.dir, t), away);
			if (d < least) {
				// Out on the side it was sent to.
				const side = Math.sign(all[i].t - t) || Math.sign(away.dot(ray.dir)) || -1;
				to = Math.min(end, t + side * Math.max(least - d, Math.abs(all[i].t - t) * 0.5));
			}
			if (to === depths[i]) continue;
			aims[i] = to;
			weights[i] = Math.max(weights[i], 30);
		}
	}
	// What lies on a thing is never deeper than what is seen of it.
	return rows.map(({ ray, end, touching, t }, i) => ray.origin.clone().addScaledVector(ray.dir, Math.max(field.lift, Math.min(depths[i + lap], touching ? t : end))));
}
