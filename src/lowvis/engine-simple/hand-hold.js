// The hands that hold something, as the engine holds them, and how a holding hand turns toward what it holds.
//  - markHolds: on each frame, which hands of which character hold a prop or a line (one hand alone, a shared hold's
//    hands, both hands of a carry, a line's hold anchors). The clip keeps it per character as `holds` (clip.js): only
//    for a character whose hands hold something on some frame, so a clip that holds nothing keeps its bytes.
//  - holdPalms: for each hand of c that holds a prop on this frame, the face it holds (from where the hand is in the
//    prop's frame, at the hold's first frame) and the hand's own turn that sends its palm toward that face within the
//    wrist's ranges (palmTurn, arm-turn.js). The hand's own turn is fixed in the hand's frame for the whole hold, so a
//    prop fixed in one hand (take.js, share.js) moves exactly as before: only the hand turns in it. No other joint
//    turns for it: the elbow and the wrist stay where the solve puts them.
//  - planHolds: the builds that choose each hold's turn for all its frames and bring the hand to it with the reach.
import { INDEX as J } from "../rig17.js";
import { palmFor, planTurn } from "./arm-turn.js";
import { rampPlan } from "./hand-ramp.js";
import { qConj, qMul, qRotate, qSlerp } from "./math.js";
import { distTo, inwardAt, meetPoint, pointOf, propShapes } from "./touch.js";

/** The face of the hand that meets what it holds, in the hand's rest frame: the palm's but with `with` back or edge. */
const faceDir = kind => (kind === "back" || kind === "edge" ? pointOf(J.LeftHand, kind).F : undefined);

const HAND = [J.LeftHand, J.RightHand];
const DEG = 180 / Math.PI;
// planHolds: the holds of the build under way (log), the turns chosen for them (plan: hold -> planTurn), the ramps the
// build under way gives (made) and the ones it turns the hands by (ramps): character id -> hand-ramp.js rampPlan
const RUN = { log: null, plan: null, made: null, ramps: null };

/** Builds with build() and, where a hand holds a prop, twice again: with each hold's own hand turn chosen for every
 *  frame of that hold (arm-turn.js planTurn; a hold is the same in every build: the hand's own turn moves no prop), and
 *  then with the hands turned toward and from each hold on the frames next to it as well (hand-ramp.js: the turns are
 *  what the second build shows them to be). The last build is the one returned; a clip that holds nothing is built once. */
export function planHolds(build) {
	Object.assign(RUN, { log: new Map(), plan: null, made: null, ramps: null });
	try {
		const first = build(), log = RUN.log, plan = new Map();
		RUN.log = null;
		for (const [key, { slot, j }] of log) {
			const x = slot.samples.filter(Boolean);
			if (x.length) plan.set(key, planTurn(x, qRotate(qConj(x[0].q), x[0].n), j, slot.F));
		}
		if (!plan.size) return first;
		Object.assign(RUN, { plan, made: new Map() });
		const second = build();
		if (!RUN.made.size) return second;
		Object.assign(RUN, { ramps: RUN.made, made: null });
		return build();
	} finally { Object.assign(RUN, { log: null, plan: null, made: null, ramps: null }); }
}

/** After the frames of character c (c.out: its clip character, c.palmed: per frame, the hands with a hold's turn): the
 *  build that has the holds' chosen turns keeps the ramps they need, when a frame next to a hold is to turn (planHolds
 *  turns the hands by them in the build after it). */
export function holdRamps(c) {
	if (!RUN.made) return;
	const ramps = rampPlan(c.out, c.palmed, c.s);
	if (ramps.some(r => r.size)) RUN.made.set(c.id, ramps);
}

/** Adds the hands that hold on this frame to holds (Map character id -> Uint8Array of the clip's frames: 1 left, 2
 *  right). props: the engine's props (holder, hand, grips); lines: the engine's lines (anchors of kind "hold"). */
export function markHolds(holds, props, lines, f, F) {
	const mark = (id, i) => { const bits = holds.get(id) ?? holds.set(id, new Uint8Array(F)).get(id); bits[f] |= i === 0 ? 1 : 2; };
	for (const p of props) {
		if (p.grips?.length) for (const g of p.grips) mark(g.c.id, g.i);
		else if (p.holder != null && p.hand != null) mark(p.holder, p.hand);
		else if (p.holder != null) { mark(p.holder, 0); mark(p.holder, 1); } // a carry: both hands
	}
	for (const l of lines ?? []) for (const a of l.anchors ?? []) if (a.kind === "hold" && (a.hand === 0 || a.hand === 1)) mark(a.who, a.hand);
}

/** The surface of prop p that world point x meets, as an inward unit normal in the world: of its nearest drawn part
 *  (else its box), round across a rod and every way on a ball (touch.js; s: the holder's scale). */
function faceOf(p, x, s) {
	const S = propShapes(p, s, true).reduce((a, b) => (!a || distTo(b.S, x) < distTo(a.S, x) ? b : a), null).S;
	return inwardAt(S, x);
}

/** Sets U.hands[i].palm for each hand of c that holds a prop on frame f: { n: the held face's inward normal in the
 *  space the pose is solved in, f, slot }. slot (c.palms[i]): one per hold of that hand, kept while the hand holds the
 *  same prop from frame to frame, whatever the engine holds it as (alone, with other hands, in a carry), so the hand's
 *  own turn (slot.C, worked out by palmTurn) does not change while it holds. tilt: c's tilt ({ inv }) or null. shapes:
 *  prop id -> its scene shape. last(): the pose c ended the frame before (frame 0: at rest), where a hand that takes
 *  hold now is. Also U.ramp: [L, R], each hand's share of a turn next to a hold on this frame (rampHand), or null. */
export function holdPalms(c, U, props, shapes, f, last, tilt) {
	c.palms ??= [null, null];
	const held = [null, null], point = [null, null], ramps = RUN.ramps?.get(c.id);
	for (const p of Object.values(props)) {
		if (!p.size) continue;
		if (p.grips?.length) { for (const g of p.grips) if (g.c === c) { held[g.i] = p; point[g.i] = g.point; } }
		else if (p.holder === c.id) for (const i of p.hand != null ? [p.hand] : [0, 1]) { held[i] = p; point[i] = p.point ?? "wrist"; }
	}
	held.forEach((p, i) => {
		const was = c.palms[i];
		if (!p) { if (was && was.last < f) c.palms[i] = null; return; }
		if (!was || was.prop !== p.id || was.last < f - 1) {
			const key = `${c.id}/${i}/${f}`, plan = RUN.plan?.get(key), F = faceDir(point[i]);
			c.palms[i] = { prop: p.id, n: faceOf({ ...p, ball: shapes[p.id] === "sphere" }, meetPoint(last(), i, point[i] ?? "wrist", c.s), c.s), F, C: plan?.C ?? null, left: plan?.left, f0: f, last: f }; // F: the face of the hand that meets it (the back or the edge with `with`)
			if (RUN.log) { c.palms[i].samples = []; RUN.log.set(key, { slot: c.palms[i], j: HAND[i] }); }
			(c.palmLog ??= []).push({ hand: i, from: f, prop: p.id, slot: c.palms[i] });
		}
		const s = c.palms[i];
		s.last = f;
		if (U.hands[i]) U.hands[i].palm = { n: tilt ? qRotate(tilt.inv, s.n) : s.n, f, slot: s };
	});
	if (ramps) U.ramp = ramps.map(r => r.get(f) ?? null);
}

/** The clip's record of c's holds of a prop (clip.js turns): { hand: 0 left, 1 right, from: the frame it took hold,
 *  prop, off: deg the palm lies off the held face at the take where the wrist's range stopped it (planTurn) }. */
export const turnsOf = c => (c.palmLog ?? []).map(({ hand, from, prop, slot }) => ({ hand, from, prop, off: Math.round(slot.left ?? 0) }));

/** The hand turn (world, from rest) of hand joint j holding with palm, from q, the turn the solve gives that hand, and
 *  fore, its forearm's. The hold's own turn (palm.slot.C) is the one planHolds chose for it; with none yet (the build
 *  that gathers the holds), the one that puts the palm on the held face on this, the hold's first solve (arm-turn.js
 *  palmFor: the twist, then the wrist's bend, each within its range), and it is kept as the hand's own turn, so the
 *  hand keeps it while the forearm moves. slot.left: the angle (deg) between the palm and the face that is left. */
export function palmTurn(q, palm, j, fore) {
	const s = palm.slot;
	if (!s.C) { const { D, left } = palmFor(qRotate(qConj(fore), palm.n), j, s.F); s.C = qMul(qConj(q), qMul(fore, D)); s.left = left * DEG; }
	return qMul(q, s.C);
}

/** A holding hand as solve.js ends it (hand: its turn, fore: its forearm's): kept for planHolds as the hand without
 *  its own turn, while the holds are gathered. -> true: this hand has its hold's turn on this frame */
export function holdTurn(hand, fore, palm) {
	const s = palm.slot;
	if (s.samples) s.samples[palm.f - s.f0] = { q: qMul(hand, qConj(s.C)), fore, n: palm.n };
	return true;
}

/** A hand next to a hold of its own, on a frame it does not hold (solve.js; ramp: { D, w } of hand-ramp.js): its turn
 *  the part w of the way from the turn `hand` it has against its forearm `fore` to D. */
export const rampHand = (hand, fore, ramp) => qMul(fore, qSlerp(qMul(qConj(fore), hand), ramp.D, ramp.w));
