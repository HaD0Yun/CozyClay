// The hot part of a line's solve (line.js step): the push of its points out of the solid props' boxes, with the solids
// each run of points can meet found first, and the distance of two points. Each gives the same doubles, in the same
// order, as the plain test of every point against every solid with qRotate (rig17.js) and Math.hypot did.
export const RUN = 4;
const SLACK = 0.05;

/** Pushes point i of l out of the floor and the solids; returns true when it rests on a top (an upward push). rr: per
 *  solid, (its radius + R) squared; cand: the solids (indices, ascending) its run of points may be in (nearOf): the others
 *  are tested only once a push has moved the point out of box, the box cand was made for. */
export function pushOut(l, i, solids, rr, cand, box) {
	const x = l.x, R = l.R, o = i * 3;
	let top = false;
	if (x[o + 1] < R) { x[o + 1] = R; top = true; }
	for (let n = 0; n < cand.length; n++) {
		const j = cand[n], hit = pushFrom(x, o, R, solids[j], rr[j]);
		if (!hit) continue;
		if (hit === 2) top = true;
		if (x[o] >= box[0] && x[o + 1] >= box[1] && x[o + 2] >= box[2] && x[o] <= box[3] && x[o + 1] <= box[4] && x[o + 2] <= box[5]) continue; // still in the box cand was made for
		for (let m = j + 1; m < solids.length; m++) if (pushFrom(x, o, R, solids[m], rr[m]) === 2) top = true;
		break;
	}
	if (x[o + 1] < R) { x[o + 1] = R; top = true; } // a box's underside pushes no point under the floor
	return top;
}
/** Pushes the point at o of x out of solid s: 0 = not in it, 1 = pushed, 2 = pushed up onto its top. The same sums in
 *  the same order as qRotate (rig17.js) and add, written out: no arrays on the way. */
function pushFrom(x, o, R, s, rr) {
	const dx = x[o] - s.c[0], dy = x[o + 1] - s.c[1], dz = x[o + 2] - s.c[2];
	if (dx * dx + dy * dy + dz * dz > rr) return 0;
	rot(s.iq, dx, dy, dz, LO);
	const h = s.h, p0 = h[0] + R - Math.abs(LO[0]), p1 = h[1] + R - Math.abs(LO[1]), p2 = h[2] + R - Math.abs(LO[2]);
	if (p0 <= 0 || p1 <= 0 || p2 <= 0) return 0;
	const k = p0 < p1 ? (p0 < p2 ? 0 : 2) : p1 < p2 ? 1 : 2;
	LO[k] = (LO[k] < 0 ? -1 : 1) * (h[k] + R);
	rot(s.q, LO[0], LO[1], LO[2], W);
	const w0 = s.c[0] + W[0], w1 = s.c[1] + W[1], w2 = s.c[2] + W[2], up = w1 > x[o + 1] + 1e-9 && k === 1;
	x[o] = w0; x[o + 1] = w1; x[o + 2] = w2;
	return up ? 2 : 1;
}
const LO = [0, 0, 0], W = [0, 0, 0];
/** out = qRotate(q, [v0, v1, v2]) (rig17.js: qMul(qMul(q, [v, 0]), qConj(q))), term for term. */
function rot(q, v0, v1, v2, out) {
	const a0 = q[0], a1 = q[1], a2 = q[2], a3 = q[3];
	const t0 = a3 * v0 + a0 * 0 + a1 * v2 - a2 * v1, t1 = a3 * v1 - a0 * v2 + a1 * 0 + a2 * v0, t2 = a3 * v2 + a0 * v1 - a1 * v0 + a2 * 0, t3 = a3 * 0 - a0 * v0 - a1 * v1 - a2 * v2;
	const c0 = -a0, c1 = -a1, c2 = -a2, c3 = a3;
	out[0] = t3 * c0 + t0 * c3 + t1 * c2 - t2 * c1;
	out[1] = t3 * c1 - t0 * c2 + t1 * c3 + t2 * c0;
	out[2] = t3 * c2 + t0 * c1 - t1 * c0 + t2 * c3;
}
/** For each run of RUN points of l as they lie (each over the floor as pushOut first puts it), the solids whose sphere
 *  (radius + R, widened a hair against rounding) may hold one of them: out.lists[run] = indices, ascending. A run's list
 *  is made for its box grown by SLACK and kept while the run stays in that box (a list of more solids only costs tests). */
export function nearOf(l, solids, lim, out) {
	const x = l.x, R = l.R;
	out.lists ??= []; out.box ??= [];
	for (let a = 0, n = 0; a <= l.N; a += RUN, n++) {
		let x0 = Infinity, y0 = Infinity, z0 = Infinity, x1 = -Infinity, y1 = -Infinity, z1 = -Infinity;
		for (let i = a, e = Math.min(l.N, a + RUN - 1); i <= e; i++) {
			const o = i * 3, y = x[o + 1] < R ? R : x[o + 1];
			if (x[o] < x0) x0 = x[o]; if (x[o] > x1) x1 = x[o]; if (y < y0) y0 = y; if (y > y1) y1 = y; if (x[o + 2] < z0) z0 = x[o + 2]; if (x[o + 2] > z1) z1 = x[o + 2];
		}
		const b = out.box[n];
		if (b && x0 >= b[0] && y0 >= b[1] && z0 >= b[2] && x1 <= b[3] && y1 <= b[4] && z1 <= b[5]) continue;
		const g = out.box[n] = [x0 - SLACK, y0 - SLACK, z0 - SLACK, x1 + SLACK, y1 + SLACK, z1 + SLACK], list = out.lists[n] ??= []; list.length = 0;
		for (let j = 0; j < solids.length; j++) {
			const c = solids[j].c, ex = Math.max(g[0] - c[0], 0, c[0] - g[3]), ey = Math.max(g[1] - c[1], 0, c[1] - g[4]), ez = Math.max(g[2] - c[2], 0, c[2] - g[5]);
			if (ex * ex + ey * ey + ez * ez <= lim[j]) list.push(j);
		}
	}
	return out;
}

/** Math.hypot(a, b, c) as V8 computes it (its MathHypot builtin: the squares over the largest, summed with Kahan's
 *  compensation, the root times the largest; an infinite one wins over a NaN), written out so the hot loop of line.js
 *  step makes no builtin call. */
export function hypot3(a, b, c) {
	a = Math.abs(a); b = Math.abs(b); c = Math.abs(c);
	let m = 0; if (a > m) m = a; if (b > m) m = b; if (c > m) m = c; // a NaN is never the largest
	if (m === Infinity) return Infinity; if (a !== a || b !== b || c !== c) return NaN; if (m === 0) return 0;
	let sum = 0, comp = 0, n, t, p;
	n = a / m; t = n * n - comp; p = sum + t; comp = (p - sum) - t; sum = p;
	n = b / m; t = n * n - comp; p = sum + t; comp = (p - sum) - t; sum = p;
	n = c / m; t = n * n - comp; p = sum + t; sum = p;
	return Math.sqrt(sum) * m;
}

