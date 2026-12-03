// A hand's turn on its forearm, for solve.js: along the forearm (lifted toward up by U.hands[i].up), then a hold's palm
// toward its face (hand-hold.js) or the face of the hand that meets a surface laid on it (touch.js), an aim along world
// directions (own-body.js) and the way to or from a hold's turn next to it (hand-hold.js rampHand); and the rounds in
// which solve.js moves a wrist until the point of the hand that meets a place lies on it.
import { OFFSET } from "../rig17.js";
import { palmTurn, rampHand } from "./hand-hold.js";
import { touchTurn } from "./touch.js";
import { Y, Z, dot, len, mixV, norm, qConj, qFrame, qMul, qRotate, qSlerp, restFrame, sub } from "./math.js";

/** The hand turn that sends each [hand axis, direction] pair of `list` that way: the first exactly, the second as near
 *  as it can; with one pair the hand's long axis stays as near the forearm `fore` as it can (rest axis `long`). */
function aimTurn(list, fore, long) {
	const [a1, d1] = list[0], [a2, d2] = list[1] ?? (Math.abs(dot(a1, norm(long))) > 0.9 ? [Y, qRotate(qFrame(fore, Y), Y)] : [long, fore]);
	return qMul(qFrame(d1, d2), qConj(qFrame(a1, a2)));
}

/** The world turn of hand S.hand on arm A (solve.js limb: end, mid, perp, qL) with h its U.hands entry and ramp its
 *  ramp next to a hold: { q, D } (D: the hand's turn on a surface, touch.js touchTurn; null on none). */
export function handTurn(S, A, h, ramp) {
	const dir = norm(mixV(norm(sub(A.end, A.mid)), Y, h?.up ?? 0)), palm = h?.palm, tch = h?.touch;
	let q = qMul(qFrame(dir, A.perp), restFrame(OFFSET[S.hand], [0, 0, -1])), D = null;
	if (palm) q = palmTurn(q, palm, S.hand, A.qL); // a holding hand: palm toward the held face (hand-hold.js)
	else if (tch) ({ q, D } = touchTurn(q, A.qL, tch, S.hand)); // a hand on a surface: the face it meets laid on it, within the wrist's range (touch.js)
	// aim: the hand's thumb side (rest +Z) points along a world direction; axes: the held prop's axes (own-body.js)
	if (h?.aimW > 0 && !h.axes) q = qSlerp(q, qMul(qFrame(h.aim, sub(A.end, A.mid)), restFrame(Z, OFFSET[S.hand])), h.aimW);
	else if (h?.aimW > 0) { // a palm turn (C) stays the hand's own: the aim turns the hand as it would without it, then C
		const fore = norm(sub(A.end, A.mid)), x = h.axes, C = palm?.slot.C, own = list => (C ? list.map(([a, d]) => [qRotate(C, a), d]) : list), withC = r => (C ? qMul(r, C) : r);
		q = qSlerp(q, withC(qSlerp(aimTurn(own(x.a), fore, OFFSET[S.hand]), aimTurn(own(x.b), fore, OFFSET[S.hand]), x.w)), h.aimW);
	}
	if (!palm && ramp) q = rampHand(q, A.qL, ramp); // a hand next to a hold: on its way to that turn or back from it
	return { q, D };
}

/** The wrist of the next round where the wrist `wrist`, with the hand turned q, would put the point of the hand on its
 *  place from `nw`: null once it moves under 0.01 mm; the step halved from the third round. After eight, the round that
 *  left the least: within 1 mm its wrist again (null when that is this one); farther (the turn swings with the forearm,
 *  as at the end of the wrist's range or where an aim along the forearm turns the hand over), the wrist that puts the
 *  point on its place with the first round's turn (the turn of the hand at its place, which goes on from frame to
 *  frame as the place does), which the hand then keeps (st.q). st: { n, first, best, last, q }. */
export function nextWrist(st, nw, wrist, q) {
	const err = len(sub(nw, wrist)), n = st.n++;
	if (err < 1e-5) return null;
	if (n === 0) st.first = { nw, q };
	if (!st.best || err < st.best.err) st.best = { err, wrist };
	if (n < 7) return n < 2 ? nw : mixV(wrist, nw, 0.5);
	st.last = true;
	const b = st.best;
	if (b.err < 1e-3) return b.wrist === wrist ? null : b.wrist;
	st.q = st.first.q;
	return st.first.nw;
}
