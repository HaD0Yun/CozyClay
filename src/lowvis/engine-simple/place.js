// Where the hands of a place go (spec-layers.js place {prop, at, over}): a hand that holds the prop goes to the point
// where its own hold has it on the prop once the prop's centre is on `at`; so the prop is let go on `at` wherever and
// however its hands hold it. engine.js handTarget asks here first and keeps its own target (the prop's side faces at
// `at`) for a hand that does not hold the prop.
//  - more hands on it (share.js grips): the hand's place on the prop (g.g), from `at`, the prop turned as it is now;
//  - one hand alone (take.js inHand, or one grip of share.js): the prop is fixed in the hand, so where its centre comes
//    depends on how the hand is turned there: the wrist point w is the one where the hand, turned as the arm solved
//    toward w turns it (turn(w)), has the centre on `at`. It is looked for from the point found on the frame before
//    (the key's first frame: from the hand's turn now) by steps toward where the centre still misses, each kept only
//    when it leaves less of a miss and halved when not: the point settles and then stays, also where no point has the
//    centre on `at` (out of reach: the nearest it found), so the hand's blend ends on it;
//  - a carry: the two hands' midpoint where the carry's offset from it puts the centre on `at`, the prop turned as the
//    line between the hands will turn it there ({ mid(line) }: that midpoint for the line's heading, engine.js).
// The point found is kept on the key's target: after the let-go (or once no hand of the character holds the prop) the
// hand stays on the last point it was sent to, as it does for a hand that never held it.
import { INDEX as J } from "../rig17.js";
import { add, len, mul, qMul, qRotate, qY, sub } from "./math.js";
import { ARM_LEN } from "./solve.js";
import { grab } from "./prop-frame.js";
import { solveSized } from "./size.js";

const HAND = [J.LeftHand, J.RightHand], ARM = [J.LeftArm, J.RightArm];
/** The most steps a frame takes toward a one-hand place point (each one solve of the arm). */
const ROUNDS = 6;

/** From the wrist of hand i to the centre of prop p when p is fixed in that hand alone, as a function of the hand's
 *  turn; null when p is not in that hand alone. */
function fixedIn(p, c, i) {
	const g = p.grips?.length === 1 && p.grips[0].c === c && p.grips[0].i === i && p.grips[0].g && p.gripTurn ? p.grips[0] : null;
	if (g) return hq => qRotate(qMul(hq, p.gripTurn), g.g.map(v => -v));
	if (!p.grips && p.holder === c.id && p.hand === i && p.grip) return hq => qRotate(hq, p.grip);
	return null;
}

/** The world point hand i of character c goes to for a place of prop p at `at`, or { mid } for a carry (mid(line): the
 *  point the two hands' midpoint goes to when the line from the right hand to the left heads `line`, rad), or null when that hand does not hold p. s: the prop's place and turn as the current
 *  pass reads it (share.js at0 / at1); pose: c's pose the hand's turn is read from; turn(t): the hand's turn with the
 *  arm solved toward world point t (none: the turn of pose); start: the point found on the frame before. */
function placeHand(p, c, i, at, { s = p.at1 ?? p.at0 ?? p, pose = c.world ?? c.poseNow, turn = null, start = null } = {}) {
	const off = fixedIn(p, c, i);
	if (off && pose) {
		const t0 = sub(at, off(pose.quat[HAND[i]]));
		if (!turn) return t0;
		const left = w => sub(sub(at, off(turn(w))), w); // from w to where the wrist would have the centre on `at`, the hand turned as at w
		let t = start ?? t0, r = left(t), rl = len(r), by = 1;
		for (let n = 0; n < ROUNDS && rl > 1e-4; n++) {
			const next = add(t, mul(r, by)), rn = left(next), nl = len(rn);
			if (nl < rl) { t = next; r = rn; rl = nl; by = Math.min(1, by * 2); } else by /= 2;
		}
		return t;
	}
	const g = p.grips?.find(x => x.c === c && x.i === i && x.g);
	if (g) return add(at, qRotate(s.q, g.g));
	if (!p.grips && p.holder === c.id && p.hand == null && !p.slide && p.off) return { mid: line => add(at, qRotate(qY(line + p.yawOff), p.off)) };
	return null;
}

/** Why a place that let go of prop p off its target `at` did so, on the frame its hands let go (engine.js events,
 *  before the let-go): for each hand of c that holds p, how far it ended from the point the place sent it to
 *  (placeHand) and how far that point lies past the arm's reach from its shoulder (metres; 0 inside the reach). [] when
 *  no hand of c holds it, or c has no pose yet. */
export function placeWhy(p, c, at) {
	const pose = c.world;
	if (!pose) return [];
	return [0, 1].flatMap(i => {
		const t = placeHand(p, c, i, at, { s: p, pose });
		if (!t || t.mid) return [];
		return [{ i, d: len(sub(pose.pos[HAND[i]], t)), beyond: Math.max(0, len(sub(t, pose.pos[ARM[i]])) - ARM_LEN * c.s) }];
	});
}

/** The target of hand i of character c (body state B, size k) for a place key's target `to` ({ at, prop, placing }) on
 *  prop p: true with to.sent the point, when the hand holds p (placeHand; a carry: the hand on the prop's side about the
 *  midpoint, for the heading the two hands' line takes there) or held it earlier in this key (the last point it was sent
 *  to); false: engine.js keeps its own target. The arm is solved toward a point from c's last frame (c.U), the hand's
 *  own blend left out, to read the hand's turn there (none for a tilted figure). */
export function placeTarget(p, c, i, to, B, k) {
	const turn = !c.tilt && c.U && (w => solveSized(B, { ...c.U, hands: c.U.hands.map((h, n) => n === i ? { ...h, from: null, to: w, w: 1, line: false, prev: undefined, flow: undefined, offset: undefined, swing: undefined, lead: undefined, led: undefined } : h) }, k).quat[HAND[i]]);
	const t = placeHand(p, c, i, to.at, { turn, start: to.found });
	if (t?.mid) {
		let m = t.mid(0);
		for (let n = 0; n < 3; n++) { const l = grab(m, p, B, 1, k, 0), r = grab(m, p, B, -1, k, 0); m = t.mid(Math.atan2(l[0] - r[0], l[2] - r[2])); }
		to.sent = grab(m, p, B, i ? -1 : 1, k, 0);
	} else if (t) to.sent = to.found = t;
	return !!to.sent;
}
