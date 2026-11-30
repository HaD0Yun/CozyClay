// The frame a hand takes hold of a prop (a hold, spec-layers.js holdKeys), and a prop in one hand alone (engine.js).
//  - On the hold's own frame each named hand gets its place on the prop: `at`, else where the hand is then or, from
//    farther than a wrist's pad off the prop, the point that far off its surface nearest the hand. With over 0 (the
//    default with no `at`), or when every named hand is within a wrist's pad of its place, the hands take hold on that
//    frame (a hand with no `at` stays where it is); else they go to their places over `over` frames and take hold when
//    that ends. Either way the prop is not moved to the hand: a hand still off its place pulls it there.
//  - A prop in one hand alone is fixed in that hand as it lies on the first frame the hand has it.
import { INDEX as J } from "../rig17.js";
import { add, clamp, len, mul, qConj, qMul, qRotate, sub } from "./math.js";
import { PAD } from "./prop-frame.js";
import { solveSized } from "./size.js";
import { ARM_LEN } from "./solve.js";
import { distTo, meetPoint, pointOf, propShapes, towardOn } from "./touch.js";

const HAND = [J.LeftHand, J.RightHand], ARM = [J.LeftArm, J.RightArm];
/** A point l in prop p's own frame brought to within pad of its box: the nearest point at most pad off its surface. */
const onBox = (p, l, pad) => {
	const q = l.map((v, n) => clamp(v, -p.size[n] / 2, p.size[n] / 2)), d = len(sub(l, q));
	return d > pad ? add(q, mul(sub(l, q), pad / d)) : l;
};

/** The point of prop p's surface (its nearest drawn part) where world point y meets it from x, in p's own frame (s: the
 *  scale of the body whose hand it is). */
const onSurface = (p, s, y, x) => {
	const S = propShapes(p, s, true).reduce((a, b) => (!a || distTo(b.S, y) < distTo(a.S, y) ? b : a), null).S;
	return qRotate(qConj(p.q), sub(towardOn(S, y, x), p.c));
};

/** A hold event e of character c on its own frame f (e.wait, from holdKeys): settles each hand's place and when the
 *  hands take hold. Returns true when they take hold on frame f; else the event moves to the frame its `over` ends.
 *  The hand is where c ended the frame before (frame 0: at rest), the prop where it is at the start of frame f. */
export function settleHold(e, c, f, p) {
	if (!p) throw new Error(`engine-simple: ${c.id} hold at frame ${f}: no prop "${e.prop}" in the scene`);
	const { over, hands } = e.wait, pose = c.world ?? solveSized(c.body[f], {}, c.s), pad = PAD * c.s;
	let off = 0;
	for (const h of hands) {
		const kind = h.place.with ?? "wrist", x = meetPoint(pose, h.i, kind, c.s), hand = qRotate(qConj(p.q), sub(x, p.c)); // the point of the hand its place is for (touch.js)
		h.near = h.place.at === undefined;
		const surface = kind !== "wrist" && onSurface(p, c.s, h.place.at ? add(p.c, qRotate(p.q, h.place.at)) : x, x);
		h.place.at ??= surface ?? onBox(p, hand, pad);
		h.off = len(sub(hand, surface ?? h.place.at));
		off = Math.max(off, h.off);
	}
	delete e.wait;
	if (over > 0 && off > pad) { e.f = f + over; return false; }
	for (const h of hands) { // take hold now: no blend, the keep key from this frame (no at: where the hand is; its palm, or the point with names, within a pad of the prop: on the surface there)
		if (h.blend) h.list.splice(h.list.indexOf(h.blend), 1);
		h.keep.f = f;
		if (h.near && ((h.place.with ?? "wrist") === "wrist" || h.off > pad)) delete h.keep.place;
		h.list.sort((a, b) => a.f - b.f || (a.auto ? 0 : 1) - (b.auto ? 0 : 1));
	}
	e.f = f;
	return true;
}

/** Prop p held in one hand alone (p.hand) by character c, after c's pose of this pass on frame f: fixed in the hand as
 *  it lay there on the first pass that has it (p.gq: its turn in the hand, p.grip: its centre from the wrist in the
 *  hand's frame), the wrist on its box grown by a wrist's pad. A wrist off that box pulls the prop to it on that frame:
 *  the hand's took (how far) and tookWhy, as share.js gives them a hand that takes hold of a shared prop. */
export function inHand(p, c, f) {
	const pose = c.poseNow, i = p.hand, hp = pose.pos[HAND[i]], hq = pose.quat[HAND[i]];
	if (!p.gq) {
		const kind = p.point ?? "wrist", x = meetPoint(pose, i, kind, c.s), l = qRotate(qConj(p.q), sub(x, p.c)), g = kind === "wrist" ? onBox(p, l, PAD * c.s) : onSurface(p, c.s, x, x); // the point of the hand that holds it, on its surface (touch.js)
		p.gq = qMul(qConj(hq), p.q); p.grip = sub(mul(pointOf(HAND[i], kind).off, c.s), qRotate(p.gq, g));
		const beyond = len(sub(add(p.c, qRotate(p.q, g)), pose.pos[ARM[i]])) - ARM_LEN * c.s;
		p.took = { f, d: len(sub(l, g)), why: { slow: c.solved.slow[i], beyond, near: true, point: kind } };
	}
	if (p.took.f === f) Object.assign(c.U.hands[i], { took: p.took.d, tookWhy: p.took.why, prop: p.id, key: c.U.hands[i].by ?? c.U.hands[i].key }); // the hold's own frame
	p.q = qMul(hq, p.gq); p.c = add(hp, qRotate(hq, p.grip));
}
