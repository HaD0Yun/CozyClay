// A prop's mass (scene `mass`, kilograms) and what the engine does with it. A prop with no mass weighs nothing and
// nothing here touches it. Every value is a function of the mass, where the load is against the body, and the body's own
// size (s: its scale); none is for one object.
//  - The load's moment: mass x horizontal distance from the holder's Hips line. A body carries at most LIMIT x s^4
//    kg m (its own mass, BODY_MASS x s^3, times its arm, s), and never more than LOAD x s^3 kg: the NIOSH lifting
//    equation's load constant (23 kg) at its horizontal factor's 25 cm (23 kg x 25 / H, H >= 25 cm), for a body of scale 1.
//  - The default carry: where a hold's own keep key places a holding hand (no pose of that hand since the take), the
//    hands move in, over SPAN frames after the dwell, toward the cheapest carry posture (upper arm hanging, elbow at
//    90 deg, hands at elbow height; the prop's near face a wrist's pad in front of the chest), by k = the load's mass
//    against what the body carries at the forward distance the arm brought it to (0..1): a light load stays, a load at
//    that limit comes all the way. Only the forward and up parts move: a load at the side stays at the side.
//  - Balance: the body's centre of mass goes the other way from the load, so the two together stay over the feet: the
//    chest leans away by the angle a body of the figure's mass, pivoting at its centre of mass height, would lean
//    (atan(m x d / (body mass x HC)); sideways too), and the pelvis shifts for the rest of the shift, both bounded, and
//    both for a load of LOAD x s^3 at the most (the most the body carries at all: past it the body does no more, and
//    the load row tells the kilograms past).
//  - The reach assist's let-go (with or without a mass): a hold's place that the assist bent the body for goes up with
//    the shoulders once the body travels (or a mass has rested its dwell), eased in and out (solve.js), and what it
//    holds is kept in front of the body where the arms reach that: its centre its half depth and a wrist's pad ahead
//    of the chest's front, unless the prop lies beside the body.
//  - Timing: the first pose key of a holding hand after the take waits DWELL frames from the contact (more as the mass
//    nears LOAD), within its own frames, and blends slower at its start (its blend u to the power 1 + q). The reach to
//    the prop and the let-go are not changed. Where the key has too few frames for it, aux.lifts says so.
import { INDEX as J, OFFSET, REST } from "../rig17.js";
import { bodyParts } from "./body-parts.js";
import { PAD } from "./prop-frame.js";
import { add, clamp, dot, len, mul, poseEase, qRotate, qY, sub } from "./math.js";

/** kg: the figure of scale 1 (1.82 m tall), an adult of that height at a body mass index of about 21. */
export const BODY_MASS = 70;
/** kg and m: the NIOSH lifting equation's load constant and the horizontal distance it holds at. */
const LOAD = 23, AT = 0.25;
/** kg m: the most a body of scale 1 carries, as mass x horizontal distance. */
export const LIMIT = LOAD * AT;
/** s: the time from contact to lift-off of a light load (Hamilton et al. 2007: 176 ms at 50 g); a load at LOAD takes
 *  twice that (a chosen bound: the effect per kilogram is not measured for whole-body lifts). */
const GRIP = 0.176;
/** frames: the default carry's move, the engine's default blend. */
const SPAN = 12;
/** frames: the least a lift key keeps for its blend after its dwell. */
const MIN_LIFT = 4;
/** rad: the most the balance leans the chest (about 10 deg) each way. */
const LEAN_MAX = 0.17;
/** 0..1: how much of the load's balance a body takes while the reach assist hinges its hips by `bend` (rad): all of it
 *  up to none at 0.15 rad (about 9 deg), so the balance does not push the hands the assist bends toward further away. */
export const free = bend => clamp(1 - bend / 0.15);
const SHOULDERS = [0, REST[J.LeftArm][1] - REST[J.Hips][1], REST[J.LeftArm][2] - REST[J.Hips][2]]; // the shoulders' midpoint over the Hips, standing
const HC = REST[J.Hips][1]; // the body's centre of mass height, about the Hips joint's
const ELBOW = REST[J.LeftArm][1] - REST[J.Hips][1] - len(OFFSET[J.LeftForeArm]); // elbow height over the Hips, the upper arm hanging
const FORE = REST[J.LeftArm][2] - REST[J.Hips][2] + len(OFFSET[J.LeftHand]); // the wrist ahead of the Hips with the forearm level
const CHEST = ["block", "cube"].map(l => bodyParts(l).find(q => q.name === "Spine2"));
const FRONT = REST[J.Spine2][2] - REST[J.Hips][2] + Math.max(...CHEST.map(p => p.c[2] + p.h[2])); // the chest's front, either look
const HALF = Math.max(...CHEST.map(p => Math.abs(p.c[0]) + p.h[0])); // the chest's half width, either look
/** Half of prop p's extent along world direction d (its box, as it is turned now). */
const halfAlong = (p, d) => [0, 1, 2].reduce((sum, a) => sum + Math.abs(dot(qRotate(p.q, [0, 1, 2].map(b => +(a === b))), d)) * p.size[a] / 2, 0);

export const massOf = p => (Number.isFinite(p?.mass) && p.mass > 0 ? p.mass : 0);
/** kg a body of scale s carries at horizontal distance d (m) from its Hips line. */
export const carries = (s, d) => LIMIT * s ** 4 / Math.max(d, AT * s);
/** 0..1: the mass against the most a body of scale s carries at all. */
const share = (m, s) => clamp(m / (LOAD * s ** 3));
/** Frames from contact to lift-off of mass m for a body of scale s at fps. */
export const dwellOf = (m, s, fps = 24) => Math.round(fps * GRIP * (1 + share(m, s)));
/** A point in the yaw frame of body state B (from its Hips), and back. */
const local = (p, B) => qRotate(qY(-B.yaw), sub(p, B.p)), world = (v, B) => qRotate(qY(B.yaw), v);
/** The part of the default carry's move done on frame f of a keep key k (0 before the dwell). */
const ramp = (k, f) => poseEase("inout")(clamp((f - k.f - k.near.dwell) / SPAN)) ** (1 + k.near.q);

/** How many hands of character c hold prop p now, of how many in all. */
function handsOn(c, p) {
	if (p.grips) return [p.grips.filter(g => g.c === c).length, p.grips.length];
	if (p.holder !== c.id) return [0, 1];
	return p.hand != null ? [1, 1] : [2, 2];
}

/** The default carry of a hold's keep key k of hand i (spec-layers.js holdKeys: k.prop), for character c at body state B
 *  on frame f: h.to moves toward the cheapest carry. keepOf(q, j): that keep key's place in the yaw frame. Sets k.near
 *  on its first frame (shared by the hold's keep keys: c.nearBy) and k.moved once the hand has left its place. */
export function carryNear(c, i, k, f, B, h, props, keepOf, U) {
	const p = props[k.prop], m = massOf(p);
	liftOf(c, k, U);
	if (!m || !h.to || !handsOn(c, p)[0]) return;
	if (!k.near) {
		const tag = `${k.by}|${k.prop}`, mine = (c.nearBy ??= {})[tag];
		if (mine?.f === k.f) k.near = mine;
		else {
			const keeps = [0, 1].flatMap(j => c.keys[j ? "R" : "L"].filter(q => q.auto && q.by === k.by && q.prop === k.prop && q.f === k.f).map(q => keepOf(q, j)));
			const s = c.s, up = k.lift ? sub(mul(SHOULDERS, s), k.lift.s0) : [0, 0, 0]; // where the hands and the load are once the reach assist has let go (liftOff: with the shoulders, standing)
			const M = add(mul(keeps.reduce(add, [0, 0, 0]), 1 / keeps.length), up), P = add(local(p.c, B), up);
			const half = halfAlong(p, world([0, 0, 1], B));
			let dz = Math.min(0, FORE * s - M[2]);
			dz = Math.max(dz, (FRONT + PAD) * s + half - P[2]); // the near face stays in front of the chest
			// the moment of the load ahead against the most the body carries: ahead where it is carried, which after the reach
			// assist's let-go is no nearer than it stays clear of the body (liftOff), unless it lies beside the body
			const beside = Math.abs(P[0]) - halfAlong(p, world([1, 0, 0], B)) >= HALF * s, far = k.lift && !beside ? Math.max(P[2], (FRONT + PAD) * s + half) : P[2];
			const w = clamp(m * Math.max(0, far) / (LIMIT * s ** 4));
			k.near = c.nearBy[tag] = { f: k.f, d: [0, (ELBOW * s - M[1]) * w, dz * w], dwell: dwellOf(m, s), q: share(m, s) };
		}
	}
	const u = ramp(k, f);
	if (u <= 0) return;
	h.to = add(h.to, world(mul(k.near.d, u), B));
	k.moved = true;
}

/** A pose key k of a holding hand that follows the keep key `prev` of a hold of a prop with a mass: it waits the rest
 *  of the dwell (k.dwell frames from its own frame) and blends slower at its start (k.slow). aux.lifts: where its frames
 *  were too few for the dwell (want, got). */
export function liftKey(c, k, prev, props, aux) {
	if (!prev?.auto || !prev.prop || k.auto || k.to === "keep") return;
	const p = props[prev.prop], m = massOf(p);
	if (!m) return;
	const want = Math.max(0, dwellOf(m, c.s) - (k.f - prev.f)), got = Math.max(0, Math.min(want, Math.round(k.over) - MIN_LIFT));
	if (want > got) (aux.lifts ??= []).push({ prop: p.id, who: c.id, f: k.f, over: k.over, want, got });
	k.dwell = got; k.slow = 1 + share(m, c.s);
}
/** The blend of hand key k on frame f (prog: the plain one): after its dwell, slower at its start. */
export const liftU = (k, f, prog) => (k.slow ? clamp((f - k.f - k.dwell) / Math.max(1, k.over - k.dwell)) ** k.slow : clamp(prog(k, f)));

/** The balance of character c at body state B on frame f against every prop with a mass it holds (its share of the
 *  hands): U.lean (chest, back from a load ahead), U.roll (chest, away from a load at the side); c.held: the load for
 *  balance.js, which shifts the pelvis while the body and the load together are not over the feet.
 *  aux.load[c.id][f]: [kg held, m from the Hips line, lean deg, roll deg, mm the joint centre of mass lies outside the
 *  supports before the shift, after it] (the last two when the body stands on supports). */
export function balance(c, f, B, U, props, aux) {
	let m = 0, mx = 0, mz = 0;
	const at = [0, 0, 0];
	for (const p of Object.values(props)) {
		const kg = massOf(p);
		if (!kg) continue;
		const [mine, all] = handsOn(c, p);
		if (!mine) continue;
		const lift = poseEase("inout")(clamp((f - (p.takenAt ?? f) - dwellOf(kg, c.s)) / SPAN)), w = kg * mine / all * lift, P = local(p.c, B);
		m += w; mx += w * P[0]; mz += w * P[2]; for (let k = 0; k < 3; k++) at[k] += w * p.c[k];
	}
	if (!aux.mass) return;
	(aux.load[c.id] ??= [])[f] = m ? [m, Math.hypot(mx, mz) / m] : null;
	if (!m) return;
	const most = Math.min(1, LOAD * c.s ** 3 / m); // the balance answers a load up to the most the body carries at all: past it the row tells (pi/load-rows.mjs)
	const Mb = BODY_MASS * c.s ** 3, hc = HC * c.s, k = free(c.pose?.assist?.bend ?? 0), lean = k * clamp(Math.atan2(mz * most, Mb * hc), -LEAN_MAX, LEAN_MAX), roll = k * clamp(Math.atan2(mx * most, Mb * hc), -LEAN_MAX, LEAN_MAX);
	U.lean = (U.lean ?? 0) - lean; U.roll = roll;
	const row = aux.load[c.id][f];
	row.push(-lean * 180 / Math.PI, roll * 180 / Math.PI);
	c.held = { f, m: m * most, all: m, at: at.map(v => v / m), travel: moving(c, f) || low(c, f), row }; // m: what the shift answers, all: what is held (the record); travel: no shift (balance.js), a body that steps or sits is not at rest on its feet
}

/** k.lift: the reach assist's hinge and drop, the hip shift and s0, the shoulders' midpoint in the yaw frame (from the
 *  Hips point of the body layer), on the first frame of a hold's keep key k, when the assist bent the body for the take
 *  (null when it did not). */
function liftOf(c, k, U) {
	const a = c.pose?.assist;
	if (k.lift !== undefined) return;
	k.lift = a && (a.bend > 0.02 || a.drop > 0.01) ? { bend0: a.bend, d0: a.drop, hip0: U.hip, s0: local(mul(add(c.pose.pos[J.LeftArm], c.pose.pos[J.RightArm]), 0.5), c.prevB) } : null;
}
/** A hold's keep key k of hand i after a take the reach assist bent the body for (k.lift), from the first frame it
 *  holds on which the body travels (travelling; a take made while it travels is not let go) or, for a prop with a mass, from its lift-off (the dwell after
 *  the take), to the key's end: its place goes with the Hips as the assist lets go at its own rate (solve.js h.lift), so
 *  the body straightens and the held prop comes up with the hands; what it holds stays in front of the body (clear: the
 *  prop's centre at least its half depth and a wrist's pad ahead of the chest's front, unless the prop lies beside the
 *  body; n: the frames since the let-go began). extra: what the default carry added (world). */
export function liftOff(c, k, f, h, U, extra, props) {
	liftOf(c, k, U);
	if (!k.lift || !Array.isArray(k.to) || !h.to || !(k.lifting || (handsOn(c, props[k.prop])[0] && bothKept(c, k, f, props[k.prop]) && ((travelling(c, f) && !travelling(c, k.f)) || (k.near && f >= k.f + k.near.dwell))))) return; // begins only while it holds
	if (k.clear === undefined) { // what it holds, as far ahead of the Hips line as its own depth and the chest's front ask, unless it lies beside the body
		const p = props[k.prop], B = c.body[f], P = local(p.c, B);
		k.clear = Math.abs(P[0]) - halfAlong(p, world([1, 0, 0], B)) < HALF * c.s ? { need: (FRONT + PAD) * c.s + halfAlong(p, world([0, 0, 1], B)), dz: P[2] - k.to[2] } : null;
		k.liftAt = f;
	}
	h.lift = { at: k.to, extra, ...k.lift, n: f - k.liftAt, clear: k.clear }; k.moved = k.lifting = true; // once let go, it stays let go while this key holds
}

/** Whether character c's body layer steps on frame f: its Hips point, its heading or a foot moves along the floor
 *  between frame f - 1 and f or between f and f + 1 (a walk, a run, a push, a turn, a step). */
function moving(c, f) {
	const sig = B => B && [B.p[0], B.p[2], B.yaw, ...B.feet.flatMap(ft => [ft.a[0], ft.a[2]])], a = sig(c.body[f]);
	return [c.body[f - 1], c.body[f + 1]].some(B => B && sig(B).some((v, k) => Math.abs(v - a[k]) > 1e-6));
}
/** Whether every hand of character c on the prop of keep key k still has a keep key of that hold on frame f (a hand a
 *  pose moved is not carried up with the other, so what they hold is not turned between them). */
function bothKept(c, k, f, p) {
	const hands = p.grips ? p.grips.filter(g => g.c === c).map(g => g.i) : p.hand != null ? [p.hand] : [0, 1];
	return hands.every(i => { const q = c.keys[i ? "R" : "L"].findLast(x => x.f <= f); return q?.auto && q.by === k.by && q.prop === k.prop; });
}
/** Whether character c travels on frame f: a frame of a walk, run or push (c.travels) on which its Hips point moves. */
const travelling = (c, f) => f > 0 && c.travels.some(([s, e]) => f >= s && f < e) && Math.hypot(c.body[f].p[0] - c.body[f - 1].p[0], c.body[f].p[2] - c.body[f - 1].p[2]) > 1e-5 * c.s;
/** Whether character c's body layer sits, kneels or lies on frame f: its Hips point below 0.85 of its standing height. */
const low = (c, f) => c.body[f].p[1] < 0.85 * REST[J.Hips][1] * c.s;

/** The engine's notes (notes.js) of a clip with a prop with a mass: the weight note says that a mass changes it. */
export const massNotes = notes => notes.map(n => (n.startsWith("a held prop has no weight and pulls no body") ? "a held prop has no weight and pulls no body unless it has a mass (scene): it goes where the hands that hold it put it" : n));
