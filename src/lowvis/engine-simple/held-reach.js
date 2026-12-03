// Held places carried with the Hips for solve.js (load.js liftOff): where a held hand is put as the body moves, and the
// places kept in the reach of the shoulders, what they hold kept clear of the body where the arms can.
import { INDEX as J, OFFSET, REST } from "../rig17.js";
import { Z, add, clamp, dot, len, mixV, mul, qRotate, sub } from "./math.js";

const ELBOW_UP = REST[J.LeftArm][1] - REST[J.Hips][1] - len(OFFSET[J.LeftForeArm]); // the elbow over the Hips, the upper arm hanging
export const EASE = 6; // frames over which the reach assist's let-go of a held place comes to its rate and leaves it

/** A held hand's place carried with the Hips (engine-simple/load.js liftOff: at, its place in the yaw frame from the
 *  Hips as the body stood on the frame it took hold, bend0 the assist's hinge and d0 its drop then, hip0 the hip shift;
 *  s0 the shoulders' midpoint then; extra: world offset): it keeps its place against the shoulders' midpoint `mid` (from
 *  s0, else from the Hips), so it rises and moves back with them as the reach assist lets go, both hands of a hold by the
 *  same move (what they hold keeps its turn against the body); it rises no higher than where it was taken or the elbows
 *  hang, whichever is higher (top). Returns [the place, top, with clear { need, dz } (what it holds, its centre dz ahead
 *  of the place, is to stay need ahead of the Hips line): { z: how far ahead that centre is, need, gone: the part of the
 *  frames the assist takes to let go (its hinge and drop at their rates, and the ease) that have passed }, else null]. */
export function lifted(L, B, yawQ, U, back, drop, mid) {
	const top = B.p[1] + Math.max(L.at[1], ELBOW_UP) + (L.extra?.[1] ?? 0);
	const out = t => [t, Math.max(top, t[1]), L.clear ? { z: dot(sub(t, B.p), qRotate(yawQ, Z)) + L.clear.dz, need: L.clear.need, gone: clamp((L.n + 1) / (EASE + Math.max(L.bend0 / 0.09, L.d0 / 0.035))) } : null];
	if (L.s0) { const t = add(add(mid, qRotate(yawQ, sub(L.at, L.s0))), L.extra ?? [0, 0, 0]); return out([t[0], Math.min(t[1], top), t[2]]); }
	const h0 = add(L.hip0 ?? [0, 0, 0], [0, -L.d0, -(L.back0 ?? 0)]), v = add(add(U.hip ?? [0, 0, 0], [0, -drop, -back]), sub(L.at, h0));
	return out(add(add(B.p, qRotate(yawQ, v)), L.extra ?? [0, 0, 0]));
}
/** Lifted places (ups: lifted's [place, top, clear] per hand) kept in the reach R of their shoulders sh, by one move for
 *  all (what the hands hold keeps its turn). With no clear: drawn back along fwd as far as the one furthest past R asks.
 *  With clear, what they hold is also kept clear of the body where the arms can: moved ahead until its centre is need
 *  ahead, drawn back for the reach no further than that, then raised, no higher than top and the shoulder (a hand
 *  reaches further ahead the nearer the shoulder's height), and what is still past the reach drawn back all the same
 *  (the inside rows tell a prop in its holder); the places go from the first rule's to these by the part of the
 *  let-go's frames that have passed (eased: a body still bent over what it took has it under it). */
export function reached(ups, sh, R, fwd) {
	const past = pts => Math.max(0, ...pts.map((t, i) => (t ? len(sub(t, sh[i])) - R : 0))), by = (pts, d) => pts.map(t => t && add(t, d));
	const plain = ups.map(u => u && u[0]), drawn = by(plain, mul(fwd, -past(plain))), clear = ups.filter(u => u?.[2]).map(u => u[2]);
	if (!clear.length) return drawn;
	const ahead = Math.max(0, ...clear.map(c => c.need - c.z)), room = Math.min(...clear.map(c => c.z + ahead - c.need));
	let t = by(plain, mul(fwd, ahead));
	const far = past(t), back = Math.min(far, room);
	t = by(t, mul(fwd, -back));
	if (back < far) {
		let dy = 0, most = Infinity;
		t.forEach((p, i) => {
			if (!p) return;
			const d = sub(p, sh[i]), flat = Math.hypot(d[0], d[2]), under = -d[1];
			most = Math.min(most, Math.max(0, ups[i][1] - p[1]));
			if (under > 0 && len(d) > R) dy = Math.max(dy, flat < R ? under - Math.sqrt(R * R - flat * flat) : under);
		});
		t = by(t, [0, Math.min(dy, most), 0]);
		t = by(t, mul(fwd, -past(t)));
	}
	const g = Math.min(...clear.map(c => c.gone)), w = g * g * (3 - 2 * g);
	return drawn.map((p, i) => p && mixV(p, t[i], w));
}
