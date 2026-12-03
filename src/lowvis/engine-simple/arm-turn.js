// How a holding hand's turn is taken at the one joint of the arm that turns for it (hand-hold.js, solve.js).
// The figure has no forearm twist joint: the forearm's turn about its own axis (pronation, supination) is the hand
// joint's twist about the forearm. So the hand joint's turn against the forearm D (both world turns from rest:
// D = conj(forearm) x hand) is read as a twist about the hand's long axis and, after it, a bend toward the palm or the
// back (flex) and toward the thumb or the little finger's side (dev). A turn the hand needs is taken by, in order of cost:
// the spin about the palm's own normal (free: a box hand has no fingers to point, so of every turn that puts the palm on
// a face the one that uses the ranges least is taken), the twist (cheap within FOREARM, held within TWIST), and the
// wrist's bend last (held within FLEX and DEV). Where no turn that puts the palm on the face keeps the wrist within
// these on every frame of the hold, the palm is tilted off the face (TILTS); where no tilt does either, the hand keeps
// the turn the solve gives it. The elbow keeps its place: only the hand joint turns.
// Ranges (a person's functional range, not the anatomical end): wrist flexion and extension 40 deg each, radial and
// ulnar deviation together 40 deg (20 each); forearm rotation about 50 deg each way in daily tasks, its end 80 to 90.
import { INDEX as J, REST, TIPS, qAxisAngle } from "../rig17.js";
import { add, clamp, cross, dot, mul, norm, qConj, qMul, qRotate, sub } from "./math.js";

const DEG = Math.PI / 180;
const FLEX = 40 * DEG, DEV = 20 * DEG, TWIST = 85 * DEG, FOREARM = 50 * DEG;
const PALM = [0, -1, 0]; // the palm's facing at rest (the back of the hand faces up in the T-pose, rig17.js)
const LONG = { [J.LeftHand]: norm(sub(TIPS.LeftHand, REST[J.LeftHand])), [J.RightHand]: norm(sub(TIPS.RightHand, REST[J.RightHand])) };
const AXES = {}, axes = j => (AXES[j] ??= (L => { const P = norm(sub(PALM, mul(L, dot(PALM, L)))); return { L, P, K: cross(L, P) }; })(LONG[j])); // worked out once per hand

/** The hand joint's turn D against its forearm as { twist, flex, dev } (rad): the twist about the hand's long axis,
 *  then the swing of that axis in the hand's own frame, toward the palm (flex) and the thumb side (dev). */
export function wristAngles(D, j) {
	const { L, P, K } = axes(j), v = [D[0], D[1], D[2]], a = dot(v, L);
	const T = norm4([L[0] * a, L[1] * a, L[2] * a, D[3]]), s = qRotate(qMul(qConj(T), D), L);
	return { twist: 2 * Math.atan2(dot([T[0], T[1], T[2]], L), T[3]), flex: Math.atan2(dot(s, P), dot(s, L)), dev: Math.atan2(dot(s, K), dot(s, L)) };
}
const norm4 = q => { const l = Math.hypot(q[0], q[1], q[2], q[3]); return l > 1e-12 ? [q[0] / l, q[1] / l, q[2] / l, q[3] / l] : [0, 0, 0, 1]; }; // q: a plain 4-array
const wrapPi = a => Math.atan2(Math.sin(a), Math.cos(a));

/** The turn D against the forearm that sends the palm of hand joint j toward n (a direction in the forearm's rest
 *  frame) with no sideways bend: the twist that brings the palm round to n, then the bend that tilts it to n, each held
 *  within its limit. -> { D, left: rad between the palm and n that the limits leave } */
export function palmFor(n, j, F) {
	const { L, P: P0 } = axes(j), P = F ?? P0, K = cross(L, P), t = clamp(Math.atan2(dot(n, K), dot(n, P)), -TWIST, TWIST); // F: another face of the hand in place of the palm (touch.js: the back, the edge)
	const Rt = qAxisAngle(L, t), K1 = cross(L, qRotate(Rt, P)), lim = Math.abs(dot(P, P0)) > 0.5 ? FLEX : DEV, b = clamp(Math.asin(clamp(dot(n, L), -1, 1)), -lim, lim);
	const D = qMul(qAxisAngle(norm(K1), -b), Rt);
	return { D, left: Math.acos(clamp(dot(qRotate(D, P), n), -1, 1)) };
}

// The joint's range, its anatomical ends (a person's normal range of motion): flexion toward the palm 80 deg, extension
// 70, toward the thumb 20, toward the little finger 30; the forearm's twist TWIST. Past them a turn is not taken.
const RANGE = { palmar: 80, dorsal: 70, radial: 20, ulnar: 30, twist: TWIST / DEG };
/** How far past the joint's range a turn D of hand joint j against its forearm is (deg, 0 within it), with its angles in
 *  deg (tw: the twist's size, fl: + toward the palm, ul: + toward the little finger) and what it costs (touch.js). */
export function pastRange(D, j) {
	const { twist, flex, dev } = wristAngles(D, j), tw = Math.abs(wrapPi(twist)) / DEG, fl = flex / DEG, ul = (j === J.LeftHand ? dev : -dev) / DEG;
	const past = Math.max(0, tw - RANGE.twist) + Math.max(0, fl - RANGE.palmar) + Math.max(0, -fl - RANGE.dorsal) + Math.max(0, ul - RANGE.ulnar) + Math.max(0, -ul - RANGE.radial);
	return { past, tw, fl, ul, cost: 1000 * past + tw + Math.abs(fl) + 1.5 * Math.abs(ul) };
}
/** The turn D of hand joint j against its forearm held within the joint's range: its twist, its bend toward the palm or
 *  the back and its bend to a side each at its own end where D is past it (D itself within the range). */
export function withinRange(D, j) {
	if (!pastRange(D, j).past) return D;
	const { L, P, K } = axes(j), a = wristAngles(D, j), sg = j === J.LeftHand ? 1 : -1;
	const tw = clamp(wrapPi(a.twist), -TWIST, TWIST), fl = clamp(a.flex, -RANGE.dorsal * DEG, RANGE.palmar * DEG), dv = sg * clamp(sg * a.dev, -RANGE.radial * DEG, RANGE.ulnar * DEG);
	return qMul(qAxisAngle(L, tw), between(L, norm(add(add(L, mul(P, Math.tan(fl))), mul(K, Math.tan(dv))))));
}
/** What a wrist turn D costs (deg units): its use of each joint's range, the wrist's bend dearest; past the range, by far. */
function wristCost(D, j) {
	const { past, tw, fl, ul } = pastRange(D, j);
	return 1000 * past + 0.2 * tw + 2 * Math.max(0, tw - FOREARM / DEG) + Math.abs(fl) + 1.5 * Math.abs(ul);
}

/** The hand's own turn C for a whole hold (end-state comfort: the grip is chosen for every frame it is held, not
 *  for the take alone). samples: frames of the hold as built once, each { q: the hand's turn without C, fore: its
 *  forearm's } (the first is the take); m: the held face's inward normal in the hand's own frame at the take, where the
 *  palm must point. Tried: every spin about m (free: the palm stays on the face), then the palm tilted off the face by
 *  TILTS where no spin keeps every frame's wrist within its range, then no turn of its own (the hand as the solve has
 *  it) where no tilt does. A grip's cost is its worst frame's wrist cost, a fifth of its mean and 5 per deg the palm
 *  is off the face. -> { C, left: deg the palm is off the face } */
export function planTurn(samples, m, j, F = PALM) { // F: the face of the hand that meets it (touch.js: the back, the edge)
	const n = samples.length, pick = Array.from({ length: Math.min(n, 16) }, (_, k) => samples[Math.round(k * (n - 1) / Math.max(1, Math.min(n, 16) - 1))]);
	const back = pick.map(x => qConj(x.fore)); // each pick's forearm turned back, once for every grip tried
	const wrists = C => { let worst = 0, sum = 0; pick.forEach((x, k) => { const b = wristCost(qMul(back[k], qMul(x.q, C)), j); worst = Math.max(worst, b); sum += b; }); return worst + 0.2 * sum / pick.length; };
	let best = null;
	const tryTo = (mt, off) => { const R0 = between(F, mt); for (let s = 0; s < 36; s++) { const C = qMul(qAxisAngle(mt, s * 10 * DEG), R0), cost = wrists(C) + 5 * off; if (!best || cost < best.cost - 1e-9) best = { C, cost, left: off }; } };
	tryTo(m, 0);
	const u = perp(m), v = cross(m, u);
	if (best.cost >= PAST) for (const t of TILTS) for (let k = 0; k < 8; k++) { const a = k * Math.PI / 4, ax = add(mul(u, Math.cos(a)), mul(v, Math.sin(a))); tryTo(qRotate(qAxisAngle(ax, t * DEG), m), t); }
	if (best.cost >= PAST && wrists(NONE) < best.cost) best = { C: NONE, left: Math.acos(clamp(dot(F, m), -1, 1)) / DEG };
	return { C: best.C, left: best.left };
}
const TILTS = [15, 30, 50, 70, 90]; // deg: how far planTurn tilts the palm off the face where no spin keeps the wrist in range
const PAST = 1000, NONE = [0, 0, 0, 1]; // PAST: a grip's cost from which some frame's wrist is about a degree past a limit
const perp = v => norm(Math.abs(v[0]) < 0.9 ? cross(v, [1, 0, 0]) : cross(v, [0, 1, 0]));
/** The shortest turn taking unit direction a to unit direction b. */
function between(a, b) { const c = dot(a, b); if (c < -0.999999) return qAxisAngle(perp(a), Math.PI); const ax = cross(a, b), l = Math.hypot(...ax); return l < 1e-12 ? [0, 0, 0, 1] : qAxisAngle(mul(ax, 1 / l), Math.atan2(l, c)); }
