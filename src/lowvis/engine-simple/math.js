// Small vector / quaternion / easing helpers for engine-simple. Pure JS, no dependencies.
import { qAxisAngle, qConj, qMul, qRotate } from "../rig17.js";

export { qConj, qMul, qRotate };
export const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1];
export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const len = a => Math.hypot(a[0], a[1], a[2]);
export const norm = (a, fallback = Y) => { const l = len(a); return l > 1e-9 ? mul(a, 1 / l) : fallback.slice(); };
export const mix = (a, b, t) => a + (b - a) * t;
export const mixV = (a, b, t) => (Array.isArray(a) && a.length === 3 ? [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] : a.map((v, i) => v + (b[i] - v) * t)); // a plain 3-vector written out (the same sums); anything else (a typed array keeps its type) by map
export const clamp = (v, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
export const smooth = t => { t = clamp(t); return t * t * (3 - 2 * t); };
export const rad = d => d * Math.PI / 180;
/** Wraps an angle to (-PI, PI]. */
export const wrap = a => { a = (a + Math.PI) % (2 * Math.PI); return (a < 0 ? a + 2 * Math.PI : a) - Math.PI; };

/** Easing curves by name; every one maps 0..1 to 0..1 ("over" overshoots by about 10% and settles). */
export const EASE = {
	linear: t => clamp(t),
	inout: smooth,
	in: t => clamp(t) ** 2,
	out: t => 1 - (1 - clamp(t)) ** 2,
	over: t => { t = clamp(t); const c = 1.70158; return 1 + (c + 1) * (t - 1) ** 3 + c * (t - 1) ** 2; },
};
const minJerk = t => { t = clamp(t); return t * t * t * (10 + t * (6 * t - 15)); };
/** The ease of a body's pose key (hands, trunk, hips, head, feet): inout is the minimum-jerk curve, a person's move from
 *  rest to rest (no speed and no acceleration at either end, the fastest frame 1.875 times the mean), as far as a = 0..1
 *  of the way from the cubic. */
export const poseEase = (name, a = 1) => (name === "inout" && a > 0 ? t => smooth(t) + a * (minJerk(t) - smooth(t)) : EASE[name]);
/** How far (0..1) an inout blend whose mean step is mean may go toward the minimum-jerk curve with no step over most. */
export const toJerk = (mean, most) => clamp((most / mean - 1.5) / 0.375);

export const qX = a => qAxisAngle(X, a);
export const qY = a => qAxisAngle(Y, a);
export const qZ = a => qAxisAngle(Z, a);

export function qSlerp(a, b, t) {
	let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
	if (d < 0) { b = b.map(v => -v); d = -d; }
	let wa = 1 - t, wb = t;
	if (d < 0.9995) { const th = Math.acos(d), s = Math.sin(th); wa = Math.sin((1 - t) * th) / s; wb = Math.sin(t * th) / s; }
	if (!Array.isArray(a) || a.length !== 4) { const q = a.map((v, i) => v * wa + b[i] * wb), l = Math.hypot(...q); return q.map(v => v / l); } // a typed array keeps its type
	const q0 = a[0] * wa + b[0] * wb, q1 = a[1] * wa + b[1] * wb, q2 = a[2] * wa + b[2] * wb, q3 = a[3] * wa + b[3] * wb, l = Math.hypot(q0, q1, q2, q3);
	return [q0 / l, q1 / l, q2 / l, q3 / l];
}

/** Quaternion of the rotation matrix whose columns are the orthonormal, right-handed x, y, z. */
function qBasis(x, y, z) {
	const tr = x[0] + y[1] + z[2];
	let q;
	if (tr > 0) { const s = Math.sqrt(tr + 1) * 2; q = [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4]; }
	else if (x[0] > y[1] && x[0] > z[2]) { const s = Math.sqrt(1 + x[0] - y[1] - z[2]) * 2; q = [s / 4, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]; }
	else if (y[1] > z[2]) { const s = Math.sqrt(1 + y[1] - x[0] - z[2]) * 2; q = [(y[0] + x[1]) / s, s / 4, (z[1] + y[2]) / s, (z[0] - x[2]) / s]; }
	else { const s = Math.sqrt(1 + z[2] - x[0] - y[1]) * 2; q = [(z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4, (x[1] - y[0]) / s]; }
	const l = Math.hypot(q[0], q[1], q[2], q[3]);
	return [q[0] / l, q[1] / l, q[2] / l, q[3] / l];
}

const fixed = [];
/** qConj(qFrame(axis, pole)) for a fixed pair (a joint's rest axis and pole: only constants, so the list stays short),
 *  worked out once per pair of values: the same doubles as anew. */
export function restFrame(axis, pole) {
	for (const e of fixed) if (Object.is(e[0], axis[0]) && Object.is(e[1], axis[1]) && Object.is(e[2], axis[2]) && Object.is(e[3], pole[0]) && Object.is(e[4], pole[1]) && Object.is(e[5], pole[2])) return e[6];
	const q = qConj(qFrame(axis, pole));
	fixed.push([axis[0], axis[1], axis[2], pole[0], pole[1], pole[2], q]);
	return q;
}

/** Frame whose first axis is `axis` and whose second axis is `pole` made perpendicular to it. */
export function qFrame(axis, pole) {
	const x = norm(axis);
	let y = sub(pole, mul(x, dot(pole, x)));
	const l = len(y); // norm(y) where it is not replaced: its own length, so the same doubles
	y = l < 1e-6 ? norm(cross(x, Math.abs(x[1]) < 0.9 ? Y : Z)) : l > 1e-9 ? mul(y, 1 / l) : Y.slice();
	return qBasis(x, y, cross(x, y));
}
