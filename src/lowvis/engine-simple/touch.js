// The point of a hand that meets a surface, and how the hand lies on it.
// A hand target that lies on a thing (in it, or within MARGIN of its surface, times the body's scale) is a place for
// the point of the hand that meets it, not for the wrist joint: by default the palm, which then faces the surface. The
// surface is read from the thing's own shape at that place: a prop's box or its drawn part there (a ball for a sphere),
// a body's drawn part on a joint. A box thinner than THIN across two of its sizes and longer in the third is round
// across them (a rod): the palm meets it anywhere around it and the hand lies across it; a box thinner than THIN every
// way is a ball; any other box has flat faces, on which the hand lies flat. A place inside a thing is met where the hand
// reaches it best: of the faces (round: the ways around) whose point is no more than MARGIN further from the written
// place than the nearest one, the one that looks toward the shoulder and asks least of the wrist; a place outside it,
// where the surface is nearest. That choice is made once per key, at its start, and kept in the thing's own frame, so
// the hand stays on that face while the thing moves.
// The hand's turn (the forearm has no joint of its own for its twist, so all of it is the hand joint's) is the one that
// lays the meeting face on the surface with the hand's long axis as the surface allows (across a rod; on a flat face
// or a ball the way that asks least of the wrist, or along `fingers` when given), held within the wrist's range: where
// it is past it, each of its angles (the twist, the bend toward the palm or the back, the bend to a side) is held at its
// own end (arm-turn.js withinRange) and the rest is left (told: pi/palm-rows.mjs).
// Points of the hand (the word `with`): palm, back (the back of the hand), edge (the little finger's side), wrist (the
// joint itself: no turn of its own, as a point in the air). Sizes are those the looks draw (looks/block.js mitten: the
// palm block from just past the wrist to the knuckles 0.1 m out, 0.019 m to each face, 0.043 m to each side).
import { INDEX as J, qAxisAngle } from "../rig17.js";
import { pastRange, withinRange } from "./arm-turn.js";
import { bodyParts } from "./body-parts.js";
import { add, clamp, cross, dot, len, mul, norm, qConj, qMul, qRotate, qSlerp, sub } from "./math.js";

export const MARGIN = 0.05; // m at scale 1: a target this near a surface (or in the thing) is on it
const THIN = 0.1; // m at scale 1: a box this thin across two of its sizes is round across them (a hand closes about it)
const ALONG = 0.0575, THICK = 0.019, SIDE = 0.043; // m: the meeting points from the wrist: the middle of the palm block from 0.015 m past the wrist to the knuckles (looks/cube.js; the block look starts it 0.026 m out, 5.5 mm further), its faces, its sides (looks/block.js mitten)
const DEG = Math.PI / 180;
export const POINTS = ["palm", "back", "edge", "wrist"];
/** Of hand joint j (rest frame: the long axis +x on the left, -x on the right, the palm -y, the thumb +z): the meeting
 *  point `kind` from the wrist (scale 1) and the direction its face looks out of the hand. */
export function pointOf(j, kind) {
	const k = j === J.LeftHand ? 1 : -1;
	if (kind === "back") return { off: [k * ALONG, THICK, 0], F: [0, 1, 0] };
	if (kind === "edge") return { off: [k * ALONG, 0, -SIDE], F: [0, 0, -1] };
	if (kind === "wrist") return { off: [0, 0, 0], F: null };
	return { off: [k * ALONG, -THICK, 0], F: [0, -1, 0] };
}
/** The world point of hand i's meeting point `kind` on a pose (pos, quat) of a body of scale s. */
export function meetPoint(pose, i, kind = "wrist", s = 1) {
	const j = i ? J.RightHand : J.LeftHand;
	return kind === "wrist" || !kind ? pose.pos[j] : add(pose.pos[j], qRotate(pose.quat[j], mul(pointOf(j, kind).off, s)));
}
const LONG = j => [j === J.LeftHand ? 1 : -1, 0, 0];

const between = (a, b) => { const c = dot(a, b); if (c < -0.999999) return qAxisAngle(norm(Math.abs(a[0]) < 0.9 ? cross(a, [1, 0, 0]) : cross(a, [0, 1, 0])), Math.PI); const ax = cross(a, b), l = len(ax); return l < 1e-12 ? [0, 0, 0, 1] : qAxisAngle(mul(ax, 1 / l), Math.atan2(l, c)); };
const flat = (v, m) => sub(v, mul(m, dot(v, m)));
/** The hand's world turn (from rest) that sends face F of hand joint j along m (into the surface) and its long axis
 *  along L as far as L lies across m (none: the least turn from `ref`, the hand as the arm has it). */
function turnFor(j, F, m, L, ref) {
	if (!F) return L ? qMul(between(qRotate(ref, LONG(j)), norm(L)), ref) : ref;
	const R1 = between(F, m), l1 = qRotate(R1, LONG(j)), lw = L && flat(L, m);
	if (!lw || len(lw) < 1e-6) { // no long axis asked: the least turn from the hand as the arm has it
		const r0 = qRotate(ref, F), a = between(r0, m);
		return qMul(a, ref);
	}
	const l = norm(lw), ang = Math.atan2(dot(cross(l1, l), m), dot(l1, l));
	return qMul(qAxisAngle(m, ang), R1);
}

/** The hand's turn q (world, as the arm gives it; fore: the forearm's) on a surface (solve.js): tch { F: the face that
 *  meets it, m: into the surface, L: the long axis asked (world; either may be null), w: how far into the key, fromD:
 *  the turn against the forearm the hand had where the key began, when that was a surface's }: toward the turn they ask
 *  (turnFor), within the wrist's range, from where the key began. -> { q, D: the turn against the forearm when it is a
 *  surface's, else null } */
export function touchTurn(q, fore, tch, j) {
	const Q = tch.m || tch.L ? turnFor(j, tch.m ? tch.F : null, tch.m, tch.L, q) : null;
	if (!Q && !tch.fromD) return { q, D: null };
	const free = qMul(qConj(fore), q), want = Q ? withinRange(qMul(qConj(fore), Q), j) : free;
	const key = tch.w >= 1 ? want : qSlerp(tch.fromD ?? free, want, tch.w), D = (tch.fade ?? 1) >= 1 ? key : qSlerp(free, key, tch.fade); // fade: hand-touch.js, a target that moved off its thing
	return { q: qMul(fore, D), D: Q ? D : null };
}
/** What is left on a surface (solve.js): D the hand's turn against its forearm, q its world turn -> { off: deg between
 *  the face it meets and the surface (null with no face), twist, flex (+ toward the palm), ulnar (+ toward the little
 *  finger) in deg } */
export function touchLeft(D, q, tch, j) {
	const { F } = pointOf(j, tch.kind), r = pastRange(D, j);
	return { off: F ? Math.acos(clamp(dot(qRotate(q, F), tch.m), -1, 1)) / DEG : null, twist: r.tw, flex: r.fl, ulnar: r.ul };
}

// ---- surfaces: { type: "box" | "rod" | "ball", c, q (world), h: half sizes | R, a: a rod's axis index, H: its half length }
/** The shape a box of half sizes h (world centre c, turn q) is met as, at body scale s. */
function shapeOf(c, q, h, s, ball = false) {
	if (ball) return { type: "ball", c, q, R: h[0] };
	const thin = h.map(v => 2 * v <= THIN * s), n = thin.filter(Boolean).length;
	if (n === 3) return { type: "ball", c, q, R: Math.max(...h) };
	if (n === 2) { const a = thin.indexOf(false), r = h.filter((v, k) => k !== a); if (h[a] >= 2 * Math.max(...r)) return { type: "rod", c, q, a, R: (r[0] + r[1]) / 2, H: h[a] }; }
	return { type: "box", c, q, h };
}
/** Signed distance (m) of world point x to a shape's surface (below 0 inside). */
export function distTo(S, x) {
	const l = qRotate(qConj(S.q), sub(x, S.c));
	if (S.type === "ball") return len(l) - S.R;
	if (S.type === "rod") { const r = Math.hypot(...l.map((v, k) => (k === S.a ? 0 : v))), e = Math.abs(l[S.a]) - S.H; return e > 0 ? Math.hypot(Math.max(0, r - S.R), e) : r - S.R; }
	const d = l.map((v, k) => Math.abs(v) - S.h[k]);
	return Math.hypot(...d.map(v => Math.max(v, 0))) + Math.min(0, Math.max(...d));
}
const unit = k => [0, 1, 2].map(n => (n === k ? 1 : 0));
const FIB = Array.from({ length: 26 }, (_, n) => { const y = 1 - 2 * (n + 0.5) / 26, r = Math.sqrt(1 - y * y), t = n * 2.399963; return [r * Math.cos(t), y, r * Math.sin(t)]; });
/** Where on shape S a target at local point l meets it, with the face picked (pick.n: the outward normal in S's own
 *  frame; pick.mode "near": the nearest point, whatever the normal). -> local point */
function onFace(S, l, pick) {
	if (S.type === "ball") return mul(pick.n, S.R);
	if (S.type === "rod") {
		const ax = unit(S.a), r = flat(l, ax);
		return pick.mode === "cap" ? add(mul(ax, Math.sign(pick.n[S.a]) * S.H), len(r) > S.R ? mul(norm(r), S.R) : r) : add(mul(ax, clamp(l[S.a], -S.H, S.H)), mul(pick.n, S.R));
	}
	const p = l.map((v, k) => clamp(v, -S.h[k], S.h[k]));
	if (pick.mode !== "near") { const k = pick.n.findIndex(v => Math.abs(v) > 0.5); p[k] = Math.sign(pick.n[k]) * S.h[k]; }
	return p;
}
/** The ways a target at world point x meets shape S: [{ n (outward, S's frame), mode, depth (m from the target to the
 *  place that way gives it on the surface) }]; in a ball or a rod the way straight out through the target is one of them. */
function waysOn(S, x) {
	const l = qRotate(qConj(S.q), sub(x, S.c)), d = distTo(S, x);
	if (S.type === "ball") return d > 1e-6 ? [{ n: norm(l), depth: 0 }] : [...(len(l) > 1e-9 ? [norm(l)] : []), ...FIB].map(n => ({ n, depth: len(sub(mul(n, S.R), l)) }));
	if (S.type === "rod") {
		const ax = unit(S.a), r = flat(l, ax), e = Math.abs(l[S.a]) - S.H;
		if (e > 0 && len(r) <= S.R) return [{ n: mul(ax, Math.sign(l[S.a])), mode: "cap", depth: 0 }];
		if (d > 1e-6) return [{ n: norm(r), depth: 0 }];
		const u = norm(cross(ax, unit((S.a + 1) % 3))), v = cross(ax, u);
		return [...(len(r) > 1e-9 ? [norm(r)] : []), ...Array.from({ length: 24 }, (_, k) => add(mul(u, Math.cos(k * Math.PI / 12)), mul(v, Math.sin(k * Math.PI / 12))))].map(n => ({ n, depth: len(sub(mul(n, S.R), r)) }));
	}
	const q = l.map((v, k) => clamp(v, -S.h[k], S.h[k]));
	if (d > 1e-6) return [{ n: norm(sub(l, q)), mode: "near", depth: 0 }];
	return [0, 1, 2].flatMap(k => [1, -1].map(sg => ({ n: mul(unit(k), sg), depth: S.h[k] - sg * l[k] })));
}

/**
 * The way hand joint j meets one of `shapes` (each { S, src }) at world point x, for its meeting point kind, or null when
 * x is on none of them (farther than MARGIN x s from every surface). sh: the shoulder, fore: the forearm's world turn
 * the arm would have with the wrist at x (solve.js foreAt), fingers: a world direction the hand's long axis is to lie
 * along, or null. -> { src, n, L (S's frame; L null: the long axis the wrist asks least for, frame by frame), mode }
 */
export function pickTouch(shapes, x, j, kind, s, sh, fore, fingers, near = MARGIN) {
	const { F } = pointOf(j, kind);
	let best = null;
	for (const { S, src } of shapes) {
		if (distTo(S, x) > near * s) continue;
		const ways = waysOn(S, x), least = Math.min(...ways.map(w => w.depth));
		for (const w of ways) {
			if (w.depth > least + MARGIN * s) continue; // the written place is met where it lies: within MARGIN of the nearest way
			const lp = onFace(S, qRotate(qConj(S.q), sub(x, S.c)), w), p = add(S.c, qRotate(S.q, lp)), n = qRotate(S.q, w.n), m = mul(n, -1);
			const toSh = norm(sub(sh, p)), facing = dot(n, toSh), away = facing < 0.3 ? 300 * (0.3 - facing) : 0;
			const Ls = fingers ? [fingers] : S.type === "rod" && w.mode !== "cap" ? [1, -1].map(g => mul(cross(qRotate(S.q, unit(S.a)), n), g)) : Array.from({ length: 24 }, (_, k) => qRotate(qAxisAngle(m, k * Math.PI / 12), perpTo(m)));
			for (const L of Ls) {
				const r = pastRange(qMul(qConj(fore), turnFor(j, F, m, L, fore)), j), cost = r.tw + Math.abs(r.fl) + 1.5 * Math.abs(r.ul) + 3 * r.past + away + 1000 * w.depth; // past the range the hand turns as far as it goes (touchTurn): a face under the place still beats one far from it
				if (!best || cost < best.cost - 1e-9) best = { cost, src, n: w.n, mode: w.mode, L: fingers ? null : qRotate(qConj(S.q), L) };
			}
		}
	}
	return best && { src: best.src, n: best.n, mode: best.mode, L: best.L };
}
const perpTo = v => norm(Math.abs(v[0]) < 0.9 ? cross(v, [1, 0, 0]) : cross(v, [0, 1, 0]));
/** A pick on shape S now (S as it stands this frame) for the target at world point x: { p: the place the meeting point
 *  goes to, m: into the surface, L: the long axis asked (world, or null) }. */
export function touchNow(pick, S, x) {
	const l = qRotate(qConj(S.q), sub(x, S.c)), p = add(S.c, qRotate(S.q, onFace(S, l, pick)));
	return { p, m: mul(qRotate(S.q, pick.n), -1), L: pick.L && qRotate(S.q, pick.L) };
}
/** The way world point x meets shape S where its surface is nearest: [the way, x in S's frame]. */
function nearestWay(S, x) {
	const l = qRotate(qConj(S.q), sub(x, S.c)), w = waysOn(S, x);
	if (w.length === 1) return [w[0], l];
	const r = S.type === "rod" ? flat(l, unit(S.a)) : l; // in a rod or a ball: straight out from its axis or centre
	if (S.type !== "box" && len(r) > 1e-9) return [{ n: norm(r), depth: 0 }, l];
	return [w.reduce((a, b) => (b.depth < a.depth ? b : a)), l];
}
/** The inward normal of shape S at world point x (the way S is met from there: hand-hold.js, a held face). */
export const inwardAt = (S, x) => mul(qRotate(S.q, nearestWay(S, x)[0].n), -1);
/** The nearest point of shape S to world point x on its surface (x itself where it is on it). */
export function nearestOn(S, x) {
	const [k, l] = nearestWay(S, x);
	return add(S.c, qRotate(S.q, onFace(S, l, k)));
}
/** The point of shape S where a target at world point x meets it from y (a place given in or on S, met on the side of
 *  y: the hand's meeting point when it takes hold). */
export function towardOn(S, x, y) {
	const l = qRotate(qConj(S.q), sub(x, S.c)), w = waysOn(S, x), ly = qRotate(qConj(S.q), sub(y, S.c));
	if (w.length === 1) return add(S.c, qRotate(S.q, onFace(S, l, w[0])));
	const r = S.type === "rod" ? flat(sub(ly, mul(unit(S.a), clamp(l[S.a], -S.H, S.H))), unit(S.a)) : ly; // a rod or a ball: straight out toward y
	if (S.type !== "box" && len(r) > 1e-9) return add(S.c, qRotate(S.q, onFace(S, l, { n: norm(r) })));
	const k = w.reduce((a, b) => (dot(b.n, sub(ly, onFace(S, l, b))) > dot(a.n, sub(ly, onFace(S, l, a))) ? b : a));
	return add(S.c, qRotate(S.q, onFace(S, l, k)));
}

/** The shapes of an engine prop as the current pass reads it (final: as it ended this frame): its drawn parts, else its
 *  box (a ball for a sphere). s: the scale of the body whose hand meets it. */
export function propShapes(p, s, final = false) {
	const st = final ? p : p.at1 ?? p.at0 ?? p;
	if (p.parts?.length) return p.parts.map(b => ({ S: shapeOf(add(st.c, qRotate(st.q, b.c)), qMul(st.q, b.q), b.h, s), src: { prop: p.id, part: b.name } }));
	return [{ S: shapeOf(st.c, st.q, p.size.map(v => v / 2), s, p.ball), src: { prop: p.id } }];
}
/** The shape of the drawn part on joint jn of a body of look `look` and scale bs, the joint at frame { c, q }; null when
 *  the look draws nothing there. s: the scale of the body whose hand meets it. */
export function partShape(look, jn, fr, bs, s) {
	const b = bodyParts(look).find(x => x.joint === jn);
	return b ? { S: shapeOf(add(fr.c, qRotate(fr.q, mul(b.c, bs))), fr.q, b.h.map(v => v * bs), s), src: { joint: b.name } } : null;
}
