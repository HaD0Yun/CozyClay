// Effector-level pose solver: a body state B plus upper-body overrides U become the 17 world positions and
// rotations of the clip convention. Arms and legs are analytic two-bone IK; time comes in only as the frame before's
// values in U and, for a frame of a travel, as the frames around it in B.reach.
//
// B = { p: Hips world position, q: pelvis world quaternion, yaw: heading (rad), lean, twist: chest relative to the
//       pelvis (rad), feet: [L, R] of { a: ankle world position, q: foot world quaternion, planted, floor },
//       hands: [L, R] rest hand positions in the pelvis frame, relative to the Hips joint,
//       reach: the mark of a travel's frame (leg-reach.js) }
// U = { hands: [L, R] of { from, to: world points or null (= rest), w: blend, up: 0..1 hand turned up, offset,
//                          swing: the part of offset that the gait's arm adds to a held hand (held-swing.js), led: where
//                          the frame before had that hand without it, carried with the body (the reach assist
//                          follows the hand as its key alone would have it),
//                          flow: what the flow between keys adds to the blend, lead: that blend's point without it
//                          when the caller has it (else worked out here); the reach assist follows the lead,
//                          aim: world direction of the hand's thumb side, aimW: 0..1, or axes: { a, b, w } two
//                          lists of [hand axis, world direction] blended a to b by w (aimW still weighs them),
//                          elbow: { from, to, w, fast } world points the elbow bends toward (null = its own direction),
//                          prev: where the hand was last frame, carried with the body (limits its speed),
//                          aimed: how much of it is not the rest pose, when the caller says (else from, to and w give it) },
//       hipTurn: pelvis turn about Y over planted feet (rad), bow: forward hinge at the hips (rad),
//       lean, twist (rad), hip: [x, y, z] pelvis shift in the heading frame, look: [yaw, pitch] of the head,
//       assist: the previous frame's { bend, drop, back } of the reach assist, asked: what the hands' blends asked in the
//       frame's first pass (lowered's asked, low-reach.js), load: a held mass { kg, at } for the assist's balance, knee: the previous frame's knee [L, R] (knee.js) }
import { ANKLE_HEIGHT, INDEX as J, JOINT_COUNT, OFFSET, PARENT, REST, TIPS, qAxisAngle } from "../rig17.js";
import { holdTurn } from "./hand-hold.js"; import { handTurn, nextWrist } from "./hand-turn.js";
import { touchLeft } from "./touch.js"; import { withinRange } from "./arm-turn.js";
import { kneePole } from "./knee.js";
import { lowBalance, lowered, pastStanding } from "./low-reach.js";
import { reachAround } from "./leg-reach.js";
import { EASE, lifted, reached } from "./held-reach.js";
import { X, Y, Z, add, clamp, cross, dot, len, mix, mixV, mul, norm, qConj, qFrame, qMul, qRotate, qSlerp, qX, qY, qZ, restFrame, sub } from "./math.js";

const SIDES = [
	{ s: 1, arm: J.LeftArm, fore: J.LeftForeArm, hand: J.LeftHand, up: J.LeftUpLeg, leg: J.LeftLeg, foot: J.LeftFoot },
	{ s: -1, arm: J.RightArm, fore: J.RightForeArm, hand: J.RightHand, up: J.RightUpLeg, leg: J.RightLeg, foot: J.RightFoot },
];
export const ARM_LEN = len(OFFSET[J.LeftForeArm]) + len(OFFSET[J.LeftHand]);
const DOWN = [0.45, 0.12]; // rad, m a frame: the most the reach assist's hinge and drop grow in a frame (the hinge: the branch point's fastest, 0.29, by how much further this one goes, 1.97 against 1.5 rad at the least; the drop: a hand's own top speed, MAX_STEP)
export const LEG_LEN = len(OFFSET[J.LeftLeg]) + len(OFFSET[J.LeftFoot]);
/** Toe tip and heel (sole point under the ankle) relative to the ankle joint, in the foot's rest frame. */
export const TOE = sub(TIPS.LeftFoot, REST[J.LeftFoot]);
export const SOLE = [0, -ANKLE_HEIGHT, 0];

export const MAX_STEP = 0.12; // m per frame a hand may move in the body frame unless its key says fast (2.9 m/s)

/** Blend of two hand points along an arc about the shoulder (direction and distance apart), not through the body. */
export function arc(a, b, w, sh) {
	const da = sub(a, sh), db = sub(b, sh), d = mixV(norm(da), norm(db), w);
	// straight line instead when the two directions oppose each other or a point sits on the shoulder
	const k = clamp((len(d) - 0.1) / 0.3) * clamp((Math.min(len(da), len(db)) - 0.12) / 0.2);
	const line = mixV(a, b, w);
	return k <= 0 ? line : mixV(line, add(sh, mul(norm(d), mix(len(da), len(db), w))), k);
}

/** Elbow direction from where the hand is relative to the shoulder (chest frame): down and back for a hanging arm,
 *  out to the side as the hand rises, folds close to the shoulder or crosses the body. Continuous in the hand position. */
function elbowPole(S, sh, hand, q2) {
	const n = mul(qRotate(qConj(q2), sub(hand, sh)), 1 / ARM_LEN), up = clamp(n[1] + 0.2), fold = clamp(1 - len(n));
	return qRotate(q2, [S.s * (0.2 + 1.1 * up + 0.9 * fold + 0.5 * Math.max(0, -S.s * n[0])), -0.6 + 0.3 * up, -0.7 * (1 - up)]);
}

/** The pole that bends an elbow from `root` toward `p` (the part of it across the line to the hand `dir`). */
const toward = (p, root, dir, fallback) => { const v = sub(p, root), across = sub(v, mul(dir, dot(v, dir))); return len(across) > 1e-6 ? norm(across) : fallback; };

/** The turn that takes unit direction a the part w of the way to unit direction b, about the axis square to both
 *  (`side` when they point opposite ways). */
const turnPart = (a, b, w, side) => { const ax = cross(a, b), s = len(ax); return qAxisAngle(s > 1e-9 ? mul(ax, 1 / s) : side, w * Math.atan2(s, dot(a, b))); };

/** A wrist with no target of its own (free: 0..1, the part of it that is not aimed) under an elbow target e: the whole
 *  arm turns about the shoulder `sh` as one piece, keeping its bend, so that the elbow points at e's blend of targets;
 *  so the elbow lies on a target as far from the shoulder as the upper arm. The turn is the one that takes the arm's own
 *  elbow to the key's first target and then turns it by angle toward its second (one axis for the whole blend), so the
 *  arm swings through the frames of the blend; side: the turn's axis when two directions point opposite ways.
 *  -> { wrist, pole: the elbow's bend direction turned with the arm } */
function freeWrist(sh, w, pole, e, free, S, side) {
	const arm = limb(sh, w, pole, S.fore, S.hand, [0, 0, -1]), own = norm(sub(arm.mid, sh)), at = q => (q ? norm(sub(q, sh)) : own);
	const from = at(e.from), q = qSlerp([0, 0, 0, 1], qMul(turnPart(from, at(e.to), e.w, side), turnPart(own, from, 1, side)), free);
	return { wrist: add(sh, qRotate(q, sub(w, sh))), pole: qRotate(q, arm.perp) };
}
/** A turned arm held to the hands' top speed: its wrist goes from `prev` toward `w` along an arc about the shoulder `sh`,
 *  at most MAX_STEP, and the arm turns with it. -> { wrist, pole } */
function swingCapped(sh, prev, w, pole, side) {
	const a = sub(prev, sh), b = sub(w, sh), at = k => add(sh, mul(qRotate(turnPart(norm(a), norm(b), k, side), norm(a)), mix(len(a), len(b), k)));
	let lo = 0, hi = 1;
	for (let n = 0; n < 20; n++) { const k = (lo + hi) / 2; if (len(sub(at(k), prev)) > MAX_STEP) hi = k; else lo = k; }
	const wrist = at(lo);
	return { wrist, pole: qRotate(turnPart(norm(b), norm(sub(wrist, sh)), 1, side), pole) };
}

/** The forearm's world turn of arm i (0 left) with the shoulder at sh, the chest turned q2 and the wrist at w, the elbow
 *  bent as the solve bends it with no elbow target (a body of scale s: the turn is the same at every size). */
export const foreAt = (i, sh, q2, w, s = 1) => { const S = SIDES[i], a = mul(sh, 1 / s), b = mul(w, 1 / s); return limb(a, b, elbowPole(S, a, b, q2), S.fore, S.hand, [0, 0, -1]).qL; };

/** Two-bone IK: joints jm (middle) and je (end) hang from `root`; the middle joint bends toward `pole`. */
function limb(root, target, pole, jm, je, restPole) {
	const l1 = len(OFFSET[jm]), l2 = len(OFFSET[je]), d = sub(target, root), ld = len(d); // ld, lp: the lengths norm would take again
	const dist = Math.min(Math.max(ld, Math.abs(l1 - l2) + 1e-4), (l1 + l2) * 0.9995), dir = ld > 1e-9 ? mul(d, 1 / ld) : [0, -1, 0];
	const a = (l1 * l1 - l2 * l2 + dist * dist) / (2 * dist), h = Math.sqrt(Math.max(0, l1 * l1 - a * a));
	let perp = sub(pole, mul(dir, dot(pole, dir)));
	const lp = len(perp);
	perp = lp < 1e-6 ? norm(qRotate(qFrame(dir, Z), Y)) : lp > 1e-9 ? mul(perp, 1 / lp) : Y.slice();
	const mid = add(root, add(mul(dir, a), mul(perp, h))), end = add(root, mul(dir, dist));
	return {
		mid, end, perp,
		qU: qMul(qFrame(sub(mid, root), perp), restFrame(OFFSET[jm], restPole)),
		qL: qMul(qFrame(sub(end, mid), perp), restFrame(OFFSET[je], restPole)),
	};
}

/** B's feet with the toe tip and the heel on or over the floor: [{ q, a, lift: metres it was raised }]. */
const onFloor = B => B.feet.map(f => {
	const low = Math.min(0, qRotate(f.q, TOE)[1], qRotate(f.q, SOLE)[1]);
	return { q: f.q, a: [f.a[0], Math.max(f.a[1], (f.floor ?? 0) - low), f.a[2]], lift: Math.max(0, (f.floor ?? 0) - low - f.a[1]) };
});
/** The Hips at `hips` with the pelvis turned qP against B's planted feet (as onFloor has them) -> { lower: metres down
 *  until they are in reach, most: metres the pelvis is over their reach before that (under 0: room left; null: none planted) }. */
function inReach(hips, qP, B, feet) {
	let lower = 0, most = null;
	SIDES.forEach((S, i) => {
		if (!B.feet[i].planted) return;
		const hj = add(hips, qRotate(qP, OFFSET[S.up])), a = feet[i].a, R = 0.998 * LEG_LEN;
		const over = hj[1] - lower - a[1] - Math.sqrt(Math.max(0, R * R - (hj[0] - a[0]) ** 2 - (hj[2] - a[2]) ** 2));
		most = Math.max(most ?? -Infinity, over + lower);
		if (over > 0) lower += over;
	});
	return { lower, most };
}
/** The pelvis of a body state: B.roll tips it (rad, + = left side up). */
const pelvisOf = B => (B.roll ? qMul(B.q, qZ(B.roll)) : B.q);
/** The Hips' height over the floor of a body state as the body layer made it. */
const highOf = B => B.p[1] - Math.max(...B.feet.map(f => f.floor ?? 0));

/** A torso of posed: the Hips, pelvis, spine and chest turns and shoulders, and the hands' points (hand, lead, slow, bent)
 *  worked out by `hands` (pure) on their first read. */
class Torso {
	constructor(hips, qP, q1, q2, sh, hands) { this.hips = hips; this.qP = qP; this.q1 = q1; this.q2 = q2; this.sh = sh; this.made = null; this.hands = hands; }
	get hand() { return (this.made ??= this.hands()).hand; }
	get lead() { return (this.made ??= this.hands()).lead; }
	get slow() { return (this.made ??= this.hands()).slow; }
	get bent() { return (this.made ??= this.hands()).bent; }
}

/** The pose of body state B under the upper layer U (above); the reach assist's body for a low hand target balanced over
 *  the feet (low-reach.js). */
export const solve = (B, U = {}) => lowBalance(B, U, posed);
/** solve with the pelvis `back` m back along the heading (low-reach.js lowBalance; later: below). */
function posed(B, U, back, later) {
	const yawQ = qY(B.yaw), fwd = qRotate(yawQ, Z), H = U.hands ?? [];
	const hips0 = add(B.p, qRotate(yawQ, U.hip ?? [0, 0, 0]));
	const lean0 = B.lean + (U.lean ?? 0), twist = B.twist + (U.twist ?? 0);
	const active = H.map(h => !!h && (!!h.from || !!h.to));
	const aimed = H.map(h => h ? h.aimed ?? (h.from ? 1 - h.w : 0) + (h.to ? h.w : 0) : 0); // how much of the hand target is not the rest pose (aimed: a caller's own, balance.js)
	const turned = H.map((h, i) => !!h?.elbow && aimed[i] < 1); // a free wrist that an elbow target turns (freeWrist)
	// a hand at most MAX_STEP from where it was last frame -> [point, metres the cap held it back that the arm from the
	// shoulder sh could have gone: the part of the point past the arm's reach is not counted]
	const capped = (t, prev, sh) => {
		const d = sub(t, prev), l = len(d);
		return l > MAX_STEP ? [add(prev, mul(d, MAX_STEP / l)), Math.max(0, l - MAX_STEP - Math.max(0, len(sub(t, sh)) - ARM_LEN))] : [t, 0];
	};
	// Reach assist: when a hand target is out of arm's reach and not overhead, hinge at the hips and bend the knees.
	// It follows a hand's blend without the flow between keys (h.flow, flow.js), so the body moves as the targets ask.
	let bend = 0, drop = 0;
	// roll (rad, + = left side up): B.roll tips the pelvis, B.rollChest the chest; the spine shares the difference. The
	// turns that no hinge changes, once for all the torsos of this solve
	const roll = B.roll ?? 0, rollC = B.rollChest ?? 0, qB = roll ? qMul(B.q, qZ(roll)) : B.q, qT = qMul(qY(U.hipTurn ?? 0), qB);
	const z1 = roll || rollC ? qZ(0.5 * (rollC - roll)) : null, z2 = roll || rollC ? qZ(rollC - roll) : null, y1 = qY(0.4 * twist), y2 = qY(twist);
	const torso = (extraDrop = 0) => {
		const b = bend + (U.bow ?? 0); // bow: a hinge at the hips asked for by the spec; bend: the same hinge added by the reach assist
		const hips = [hips0[0] - fwd[0] * back, hips0[1] - drop - extraDrop, hips0[2] - fwd[2] * back];
		const qP = qMul(qT, qX(0.6 * b)), lean = lean0 + 0.4 * b;
		const q1 = qMul(z1 ? qMul(qP, z1) : qP, qMul(y1, qX(0.4 * lean)));
		const q2 = qMul(z2 ? qMul(qP, z2) : qP, qMul(y2, qX(lean)));
		const p2 = add(add(hips, qRotate(qP, OFFSET[J.Spine])), qRotate(q1, OFFSET[J.Spine2]));
		const sh = SIDES.map(S => add(p2, qRotate(q2, OFFSET[S.arm]))), s0 = sh0 ?? sh, down = drop + extraDrop; // s0, down: as they are when this torso is made (the drop moves on after it)
		return new Torso(hips, qP, q1, q2, sh, () => torsoHands(hips, sh, s0, down)); // the hands' part is worked out when it is first read (a search that reads only the shoulders makes none)
	};
	const torsoHands = (hips, sh, sh0, down) => {
		// held places carried with the hips (load.js liftOff), kept in the reach the assist keeps (0.95 of the arm) by one
		// move for both hands, so what they hold keeps its turn, and what they hold clear of the body where the arms can (reached)
		const up = H.some(h => h?.lift) ? reached(H.map(h => h?.lift && lifted(h.lift, B, yawQ, U, back, down, mul(add(sh[0], sh[1]), 0.5))), sh, 0.95 * ARM_LEN, fwd) : []; // with no held place, none
		const slow = [0, 0], lead = [], bent = [null, null], hand = SIDES.map((S, i) => {
			const h = H[i], m = h && !h.lift && last[i]; // a hand with no held place: its points depend on this torso only through the rest point, and on that only with an end at rest (last: the last torso's)
			if (m && m.free) return keptHand(m, i, h, sh, slow, lead, bent);
			const rest = add(hips, (restAt[i] ??= qRotate(B.q, B.hands[i]))); // restAt: the rest hand from the Hips, the same for every torso
			if (!h) return (lead[i] = rest);
			if (m && Object.is(m.rest[0], rest[0]) && Object.is(m.rest[1], rest[1]) && Object.is(m.rest[2], rest[2])) return keptHand(m, i, h, sh, slow, lead, bent);
			let t = h.line ? mixV(h.from ?? rest, h.to ?? rest, h.w) : arc(h.from ?? rest, h.to ?? rest, h.w, sh0[i]); // about the shoulder of the unbent body
			if (up[i]) t = up[i];
			if (h.offset) t = add(t, h.offset);
			const far = !!h.fromAt && h.w < 1 && !up[i], tb = far ? add(h.line ? mixV(h.fromAt, h.to ?? rest, h.w) : arc(h.fromAt, h.to ?? rest, h.w, sh0[i]), h.offset ?? [0, 0, 0]) : t; // fromAt: the place the key before put a point of the hand on (touch.js): while this key blends the body (and the elbow's pole, bent) follows the blend from that place, the wrist goes from where it is
			lead[i] = h.lead ?? (h.swing ? (h.led && !turned[i] ? capped(sub(tb, h.swing), h.led, sh[i])[0] : sub(tb, h.swing)) : h.flow && h.prev && !turned[i] ? capped(tb, h.prev, sh[i])[0] : tb); // the blend without its flow and without the gait's arm: what the reach assist follows
			if (h.flow) t = add(t, h.flow);
			const capT = h.prev && !turned[i] && !h.touch?.off ? t : null;
			if (capT) [t, slow[i]] = capped(t, h.prev, sh[i]); // a turned wrist is held to its speed where it ends; a wrist moved for a point of the hand, where it is placed (below)
			if (far) bent[i] = h.flow ? add(tb, h.flow) : tb;
			if (!(h.flow || h.lead || h.swing)) lead[i] = !far ? t : h.prev && !turned[i] && !h.touch?.off ? capped(tb, h.prev, sh[i])[0] : tb;
			if (!h.lift) last[i] = { free: h.from != null && h.to != null, rest, t, lead: lead[i], bent: bent[i], capT };
			return t;
		});
		return { hand, lead, slow, bent };
	};
	const last = [null, null], restAt = [null, null]; // per hand, what the last torso worked out (torsoHands)
	/** A hand's points as the last torso worked them out; only the part of its speed cap past the arm's reach is the shoulder's. */
	const keptHand = (m, i, h, sh, slow, lead, bent) => { lead[i] = m.lead; bent[i] = m.bent; if (m.capT) slow[i] = capped(m.capT, h.prev, sh[i])[1]; return m.t; };
	let sh0 = null, T = torso();
	sh0 = T.sh; const qP0 = T.qP; // qP0: the pelvis without the assist's hinge
	// Only wrist targets count: an elbow target does not move the body (an own-body one moves with it, and an elbow
	// is exactly the upper arm's length from the shoulder, so a bend overshoots as often as it lands); its row tells the gap.
	// The hands it counts are those under their shoulders' height plus 0.1 m on the body without it, each by how far its
	// point is past 0.95 of the arm; how far in front of the hips they are on that body (ahead) gives the trunk its part
	// (low-reach.js).
	const counted = SIDES.map((S, i) => active[i] && !H[i].lift && T.lead[i][1] < T.sh[i][1] + 0.1), past = (P, i) => (counted[i] ? (len(sub(P.lead[i], P.sh[i])) - 0.95 * ARM_LEN) * aimed[i] : 0);
	const need = P => Math.max(...SIDES.map((S, i) => past(P, i))), over = SIDES.map((S, i) => Math.max(0, past(T, i)));
	// The two ends of the hands' blends (low-reach.js), k = "from" | "to": where the hands are at that end, for those whose
	// end is a target (a rest end asks no posture) and that are not wholly at the other end. -> { need(P): metres the hand short most is past 0.95 of the arm,
	// ahead: how far in front of the hips those points are, 0..1, by how far each is out of the unbent body's reach }, or
	// null where none is out of that reach.
	const inFront = p => clamp((dot(sub(p, T.hips), fwd) + 0.1) / 0.3), REACH = 0.95 * ARM_LEN;
	const endOf = k => { // at: without what the gait's arm adds
		const at = H.map((h, i) => (active[i] && !h.lift && h[k] && (k === "from" ? h.w < 1 : h.w > 0) ? sub(add((k === "from" && h.fromAt) || h[k], h.offset ?? [0, 0, 0]), h.swing ?? [0, 0, 0]) : null)), on = SIDES.map((S, i) => !!at[i] && at[i][1] < T.sh[i][1] + 0.1);
		const far = (P, i) => (on[i] ? len(sub(at[i], P.sh[i])) - REACH : 0), out = SIDES.map((S, i) => Math.max(0, far(T, i)));
		return out[0] + out[1] > 0 ? { need: P => Math.max(far(P, 0), far(P, 1)), ahead: SIDES.reduce((sum, S, i) => sum + (out[i] && out[i] * inFront(at[i])), 0) / (out[0] + out[1]) } : null;
	};
	// a hand the frame's second pass has put on its place on a prop (share.js onPlaces: both ends are that place): what
	// its blend's ends asked is what the first pass found (engine.js hands it on as U.asked)
	const kept = U.asked && H.some((h, i) => active[i] && !h.lift && h.from && h.to && h.w === 1 && len(sub(h.from, h.to)) === 0) ? U.asked : null;
	let spent = false, short = 0, asked; const tried = new Map(); const frames = U.frames ?? 1; // frames: how many frames the assist may move on from the frame before (more than 1: the body as it will be by then, place.js)
	// low: on a frame of a travel the writer's hip key alone (the stride's own way down changes within the stride and moves
	// a body-keyed hand target with it: counted, the assist's posture followed the stride)
	if (!U.noAssist && need(T) > 0) ({ spent, short, asked } = lowered({ at: (b, d) => { bend = b; drop = d; const kb = Object.is(b, -0) ? "-0" : b, kd = Object.is(d, -0) ? "-0" : d, byD = tried.get(kb) ?? tried.set(kb, new Map()).get(kb); return (T = byD.get(kd) ?? byD.set(kd, torso()).get(kd)); }, /* a hinge and drop tried before (to the bit): its torso again */ need, asked: kept, ends: kept ? null : [endOf("from"), endOf("to")], ahead: over.reduce((sum, d, i) => sum + (d && d * inFront(T.lead[i])), 0) / (over[0] + over[1]), bow: U.bow ?? 0, lean0, low: Math.max(0, B.reach?.set ? -(U.hip?.[1] ?? 0) : REST[J.Hips][1] - highOf({ ...B, p: hips0 })), cap: Math.min(0.58, Math.max(0, hips0[1] - 0.45)), most: U.assist ? [SIDES.every((S, i) => !counted[i] || H[i].w >= 1) ? U.assist.bend + DOWN[0] * frames : Infinity, U.assist.drop + DOWN[1] * frames] : null }));
	// adds: what the hands' points ask of the assist on this frame (before what the frame before leaves of it); low: a hand target the standing body cannot reach (low-reach.js)
	const adds = bend + drop / LEG_LEN, low = H.some((h, i) => active[i] && !h.lift && pastStanding(B, T.lead[i], i) > 0);
	// straighten up gradually when the target comes back into reach; where a held place is let go (h.lift, n frames
	// ago) the rate eases in over EASE frames and out again as the body comes up, so the let-go starts and ends without a step
	if (U.assist && !U.noAssist) {
		const n = Math.min(...H.map(h => h?.lift?.n ?? Infinity)), rate = (most, left) => (n === Infinity ? most : Math.min(most * Math.min(1, (n + 1) / EASE), Math.max(Math.sqrt(2 * most / EASE * Math.max(0, left)), most / EASE)));
		bend = Math.max(bend, U.assist.bend - frames * rate(0.09, U.assist.bend - bend)); drop = Math.max(drop, U.assist.drop - frames * rate(0.035, U.assist.drop - drop)); bend = Math.min(bend, U.assist.bend + DOWN[0] * frames); T = torso();
	}
	// where no hand's hold writes in what follows (below), a solve asked only for how far a hand is left out of reach
	// (later "left": low-reach.js lowBalance) ends here
	const quiet = !H.some(h => h?.palm && (!h.palm.slot.C || h.palm.slot.samples));
	if (later === "left" && quiet) return { left: bend || drop ? short : undefined };
	// Feet: keep the toe tip and the heel on or over the floor, then lower the pelvis until planted feet are in reach.
	const feet = onFloor(B);
	let { lower } = inReach(T.hips, T.qP, B, feet);
	// what the legs lower the hips besides the assist's drop, for its hinge (the pelvis pitched) and its pelvis's move: the rows that tell the lowering count it
	const sunk = bend || drop || back ? Math.max(0, lower - inReach(hips0, qP0, B, feet).lower) : 0;
	if (B.reach?.set) {
		// a frame of a travel is lowered over the frames around a need as well (leg-reach.js): each of them with this
		// frame's layers on it, its hips moved as far in its own heading and its pelvis turned as much
		const move = sub(T.hips, B.p), turn = U.hipTurn ?? 0, b = bend + (U.bow ?? 0), plain = !turn && !b && !move.some(v => Math.abs(v) > 1e-12);
		const overOf = N => inReach(plain ? N.p : add(N.p, qRotate(qY(N.yaw - B.yaw), move)), plain ? pelvisOf(N) : qMul(qMul(qY(turn), pelvisOf(N)), qX(0.6 * b)), N, onFloor(N)).most;
		lower = Math.max(lower, reachAround(B.reach, overOf, plain, highOf));
	}
	if (lower > 0) T = torso(lower);

	const quat = new Array(JOINT_COUNT), pos = new Array(JOINT_COUNT);
	const place = j => { pos[j] = add(pos[PARENT[j]], qRotate(quat[PARENT[j]], OFFSET[j])); };
	const [ly, lp] = U.look ?? [0, 0];
	pos[0] = T.hips; quat[0] = T.qP; quat[1] = T.q1; quat[2] = T.q2;
	quat[3] = qMul(T.q2, qMul(qY(0.5 * ly), qX(0.5 * lp))); quat[4] = qMul(T.q2, qMul(qY(ly), qX(lp)));
	for (let j = 1; j <= 4; j++) place(j);
	const late = [0, 0], knee = [null, null], palmed = [false, false], touched = [null, null], touchD = [null, null]; // late: metres the top speed held a turned arm's elbow from where its blend had it; touched, touchD: a hand on a surface (touch.js)
	const arm = (S, i) => {
		place(S.arm);
		const e = H[i]?.elbow, sh = pos[S.arm], tch = H[i]?.touch, base = T.hand[i], palm = H[i]?.palm;
		// the pole that bends the elbow toward e's blend of targets about the line from the shoulder to the wrist w
		const aimPole = w => { const p = elbowPole(S, sh, w, T.q2), dir = norm(sub(w, sh)), own = toward(add(sh, p), sh, dir, p), at = q => (q ? toward(q, sh, dir, own) : own); return mixV(at(e.from), at(e.to), e.w); };
		const paced = w => { if (!tch?.off || !H[i].prev) return w; const [c, s] = capped(w, H[i].prev, sh); T.slow[i] = s; return c; }; // a wrist moved for a point of the hand keeps the top speed as the wrist it is
		let wrist = paced(base), A, D = null; const bent = elbowPole(S, sh, T.bent[i] ?? base, T.q2); // bent: the same in every round (below)
		for (const st = { n: 0 }; ;) { // a hand whose target is a place for its palm (or another point of it, touch.js): the wrist goes where that point, as the hand is turned there, lies on the place (the turn follows the forearm: rounds until the wrist moves under 0.01 mm, halving the step from the third, eight at most)
			let bend = bent; // the elbow bends as it does for the hand at its place (base; bent: after a key that put a point of the hand on a place, the blend from that place): moving the wrist for the palm does not swing it
			if (turned[i]) { // the free wrist turned by its elbow target; the cap holds it back unless the hand's or the elbow's key says fast
				const side = qRotate(T.q2, X), free = freeWrist(sh, wrist, bend, e, 1 - aimed[i], S, side);
				const held = H[i].prev && !e.fast && len(sub(free.wrist, H[i].prev)) > MAX_STEP ? swingCapped(sh, H[i].prev, free.wrist, free.pole, side) : free;
				wrist = held.wrist; bend = held.pole;
				if (held !== free) { T.slow[i] = len(sub(free.wrist, wrist)); late[i] = len(sub(limb(sh, free.wrist, free.pole, S.fore, S.hand, [0, 0, -1]).mid, limb(sh, wrist, bend, S.fore, S.hand, [0, 0, -1]).mid)); }
				if (aimed[i] > 0) bend = mixV(bend, aimPole(wrist), aimed[i]); // the aimed part of the wrist bends the elbow as a wrist on its target does
			} else if (e) bend = aimPole(wrist);
			A = limb(sh, wrist, bend, S.fore, S.hand, [0, 0, -1]);
			quat[S.arm] = A.qU; quat[S.fore] = A.qL;
			({ q: quat[S.hand], D } = handTurn(S, A, H[i], U.ramp?.[i])); if (st.q) quat[S.hand] = palm ? st.q : qMul(A.qL, withinRange(qMul(qConj(A.qL), st.q), S.hand)); // hand-turn.js (st.q: a turn kept where the rounds did not settle, within the wrist's range on this forearm)
			if (!tch?.off || st.last) break;
			const next = nextWrist(st, paced(sub(base, mul(qRotate(quat[S.hand], tch.off), tch.pull ?? tch.w))), wrist, quat[S.hand]); if (!next) break; wrist = next; // where the point would still be off its place (hand-turn.js)
		}
		place(S.fore); place(S.hand);
		if (palm) palmed[i] = holdTurn(quat[S.hand], A.qL, palm); // it has its hold's turn on this frame
		if (tch?.m) touched[i] = touchLeft(qMul(qConj(A.qL), quat[S.hand]), quat[S.hand], tch, S.hand); if (D && !palm) touchD[i] = D; // how far the face it meets is left off the surface (touch.js)
	};
	const leg = (S, i) => {
		place(S.up);
		const pole = add(qRotate(T.qP, Z), mul(qRotate(feet[i].q, Z), 0.5));
		const K = knee[i] = kneePole(T.qP, pos[S.up], feet[i].a, pole, U.knee?.[i], B.feet[i].floor ?? 0), L = limb(pos[S.up], feet[i].a, K.pole, S.leg, S.foot, Z);
		quat[S.up] = L.qU; quat[S.leg] = L.qL; quat[S.foot] = feet[i].q;
		place(S.leg); place(S.foot);
	};
	// later (low-reach.js lowBalance, a pose of its search that may be read for its legs and its hands' reach only): the
	// arms are made when it calls what it is given, with these inputs (they read nothing else), unless a hand's hold
	// writes there (quiet: its turn not yet set, or its solves gathered: hand-hold.js palmTurn, holdTurn); which of
	// touched and touchD the arms give, their inputs say (touch.js: a face with m; a turn on the surface with m or L, of a hand with no hold: hand-turn.js)
	const lazy = typeof later === "function" && quiet;
	if (lazy) { SIDES.forEach(leg); later(() => SIDES.forEach(arm)); } else SIDES.forEach((S, i) => { arm(S, i); leg(S, i); });
	const tells = lazy ? [H.some(h => h?.touch?.m), H.some(h => h?.touch && !h.palm && (h.touch.m || h.touch.L))] : [touched[0] || touched[1], touchD[0] || touchD[1]];
	return { pos, quat, assist: { bend, drop, ...(sunk > 1e-4 ? { sunk } : {}), ...(spent ? { spent } : {}) }, ...(low ? { low } : {}), ...(bend || drop ? { left: short } : {}), ...(asked ? { asked } : {}), adds, slow: T.slow, lead: T.lead, late, lift: feet.map(f => f.lift), knee: knee.map(({ d, side, off }) => ({ d, side, off })), palmed, ...(tells[0] ? { touched } : {}), ...(tells[1] ? { touchD } : {}) };
}
