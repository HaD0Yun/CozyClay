// The body for a hand target the standing body cannot reach (the reach assist, solve.js): how the lowering is divided
// between the hips' hinge and the legs, and the pelvis put back so that the body stays over its feet. Nothing here knows
// a motion or an object: the inputs are the hand targets (where they are against the shoulders), the figure's own
// lengths (rig17.js: legs, arms, spine) and bounds, the writer's own bow, lean and hip, and the feet where the body
// layer put them. All in the rig's own size (size.js scales a body of another size in and out).
//
// The division follows captured people who picked things up freely (29 events of 7 people, the capture note): their
// trunk (the Hips-to-Neck line) leaned about 80 deg from vertical at every hand height (median 80, quartiles 73 and 101,
// no slope with height: R2 0.01), and their knees and pelvis took the height: the pelvis came down 0.57 - 1.02 h leg
// lengths at hand height h (0.47, 0.32, 0.06 at h 0.1, 0.25, 0.5; residual SD 0.14 leg). So one scalar e, the hand
// height (leg lengths) the posture is for, gives the posture: from the height a standing hand reaches down to (STAND,
// from the rig: about 1.02) the trunk leans from where it stands toward its bound (LOW.trunk), reached where the pelvis
// starts down (TOP = 0.56, where the fit's drop is none; between 0.52 and 0.72 nobody was captured, so the trunk's rise
// there is a bound: smooth and monotone between the standing body and the captured one); below it the pelvis comes down
// along the fit (rounded over LOW.soft at its start), to the legs' bounds (the branch point's: no more than
// LOW.dropMost, Hips no lower than LOW.hipsLow). A target beside or behind the hips (ahead < 1: how far it is in front
// of them, the branch point's measure) gets that much less trunk, and the legs take that share from STAND down.
// The writer's own words count first: its bow and lean are part of the trunk, its hip key's and the body layer's
// lowering part of the drop (on a frame of a travel the hip key alone: a stride's own lowering is not a posture); the
// assist adds only what the posture for e has beyond them.
//
// That is the posture a hand ON a target asks. A hand on its way (a blend between rest and a target, or between two
// targets) is at a point between; the body then goes from standing toward what the blend's ends ask, hinge and drop in
// proportion (so trunk and legs start and arrive together, as the branch point's assist moved them), as far as the
// hand's point of that frame needs. As the branch point's assist did, it goes by rounds while a hand is short (one hand
// or both: the one short most), each round adding per metre short what a round added there, so a hand a hair short
// moves the body a hair; one that no part of the way brings nearer leaves the body where it is.
//
// Balance: captured people kept their centre of mass over the feet, 0.10 leg [0.03, 0.14] ahead of the mid-ankle point
// (50 events of 9 people), the pelvis going back (0.12 leg [0.02, 0.15]) as the trunk went forward. Here: where the
// assist adds to the body and the centre of mass (mass.js, with a held mass: load.js) lies further ahead of the ankles'
// midpoint than the furthest theirs did (LOW.comAhead), the pelvis goes back along the heading until it lies there (one
// secant step; at most LOW.backMost), the posture found again for the hand targets from there, and no further back
// than leaves a hand target further out of reach than with none, or takes a knee to the floor. The body takes a share
// of it that grows with what the assist adds (none at none, all from LOW.share on: it moves on continuously as the
// assist starts) and with how far it stands on its feet (the Hips from LOW.stand[0] to LOW.stand[1] of their standing
// height, and the lower knee from KNEE_UP to twice that over the floor: a sit or a kneel is not on them), on a frame
// with a foot planted that is not a travel's (a walk, run or push carries its centre of mass ahead of its feet).
// Hands first: where the posture at its bounds leaves a hand short, the pelvis goes forward, by what the hand is short
// (round by round, so a hand a hair short moves it a hair) and no further than the branch point's hinge pushed it
// (LOW.push); where forward brings the hand no nearer, the balance's move is made as above. Either way the pelvis
// moves on from the frame before by at most LOW.backStep, and its place is decided on what the hands ask now: where
// the frame before's rates (solve.js) hold the assist so that a hand is short, on the body without those rates.
import { INDEX as J, OFFSET, REST } from "../rig17.js";
import { add, dot, len, qRotate, qY, smooth, sub } from "./math.js";
import { BODY_MASS } from "./load.js";
import { centreOf, cornersOf, moveInside } from "./mass.js";

const LEG = len(OFFSET[J.LeftLeg]) + len(OFFSET[J.LeftFoot]), ARM = len(OFFSET[J.LeftForeArm]) + len(OFFSET[J.LeftHand]), HIPS = REST[J.Hips][1];
/** Leg lengths: the lowest a standing hand reaches, its wrist 0.95 of the arm straight under the shoulder (about 1.02). */
const STAND = (REST[J.LeftArm][1] - 0.95 * ARM) / LEG;
const LOW = Object.freeze({
	trunk: 80, // deg from vertical, over the rig's own standing lean: the bound of the trunk (captured, median of 29 / 7)
	dropAt: 0.57, dropPer: 1.02, // leg lengths: the pelvis's drop = dropAt - dropPer x e (captured fit, 29 / 7, SD 0.14)
	soft: 0.04, // leg lengths over which the drop's start is rounded (no captured event there: chosen)
	comAhead: 0.14, // leg lengths ahead of the planted ankles: the centre of mass is kept no further ahead (captured: median 0.10, from 0.03 to 0.14, 50 / 9; the far end, so the pelvis moves only for a body further over its toes than people's were)
	backMost: 0.25, // m: the most the pelvis goes back (the balance assist's own bound, balance.js ASSIST.most)
	push: 0.12, pushHinge: 1.5, // m per rad of the assist's hinge, and the most hinge counted: the most the pelvis goes forward for a hand the posture at its bounds leaves short (the branch point's assist pushed the hips so with every hinge, up to its most hinge)
	backStep: 0.015, // m a frame: the most that changes from the frame before (0.36 m/s; chosen: under the 20 mm by which a walk's own step of the Hips changes between frames)
	share: 0.1, // rad (a drop counted per leg length): what the assist adds by the time the body takes all of its balance (chosen)
	dropMost: 0.58, hipsLow: 0.45, // m: the legs' bounds, the branch point's (the knee's range on this rig: about 125 deg at them)
	stand: [0.6, 0.85], // of the standing Hips height: from none to all of the balance (a sit or kneel is not on its feet; chosen)
});
const TOP = LOW.dropAt / LOW.dropPer; // e at which the drop starts (0.56 leg)
const NEAR = 1e-4; // m: a hand short by less is on its target (a blend's end and the hand's point on it differ by micrometres)
const SLACK = 0.049 * ARM; // m: the assist keeps a hand within 0.95 of the arm; the arm itself reaches this much further (solve.js limb: 0.9995)
const FREE = 1e6; // frames (solve.js U.frames): so many that the assist's rates hold nothing
const FORWARD = 6; // the most rounds of the pelvis's move forward for a hand (each a solve)
const KNEE_UP = 0.1; // m: a knee joint this far over the floor or less lies on it (the rig's knee block's half depth; chosen): the pelvis's move back takes no knee lower than this, and a body with a knee there is not on its feet

/** rad: the Hips-to-Neck line from vertical, + forward, with the hips hinged by b and the chest leaned by lean0 (solve.js torso: the
 *  pelvis pitched 0.6 b, the spine 0.4 and the chest all of the lean, lean0 + 0.4 b, on top; each part a turn about X). */
const PARTS = [[J.Spine, 0], [J.Spine2, 0.4], [J.Neck, 1]].map(([j, k]) => [OFFSET[j][1], OFFSET[j][2], k]);
function incl(b, lean0) {
	let y = 0, z = 0;
	for (const [oy, oz, k] of PARTS) { const a = 0.6 * b + k * (lean0 + 0.4 * b), c = Math.cos(a), sn = Math.sin(a); y += oy * c - oz * sn; z += oy * sn + oz * c; }
	return Math.atan2(z, y);
}
const REST_INCL = Math.abs(incl(0, 0)); // the rig's own standing lean (its neck is behind its hips: about 6 deg)
/** The hinge (bow and the assist's together, rad, at least 0) that leans the trunk to t (rad from vertical) with the
 *  chest leaned by lean0: incl read on 97 hinges up to pi (it grows with the hinge there) and turned around between them. */
function hingeOf(lean0) {
	const kept = hinges.get(lean0); // (+0 and -0 give the same table: incl adds 0.4 b to lean0)
	if (kept) return kept;
	const N = 96, ys = Array.from({ length: N + 1 }, (_, n) => incl(Math.PI * n / N, lean0)), rising = ys.every((y, n) => !n || y >= ys[n - 1]);
	if (hinges.size >= 16) hinges.clear();
	const of = t => {
		if (ys[0] >= t) return 0;
		let n = 1;
		if (rising) { let hi = N; while (n < hi) { const m = (n + hi) >> 1; if (ys[m] < t) n = m + 1; else hi = m; } } // the first n from 1 with ys[n] >= t (N if none): what the scan below finds where ys never falls
		else while (n < N && ys[n] < t) n++;
		return Math.PI / N * (n - 1 + Math.min(1, (t - ys[n - 1]) / Math.max(1e-12, ys[n] - ys[n - 1])));
	};
	hinges.set(lean0, of);
	return of;
}
const hinges = new Map(); // the tables of the last leans (a body's lean seldom changes between two solves; the figures of a clip take turns)
/** m the drop's rounded start gives at x leg lengths past TOP. */
const ramp = x => (x >= LOW.soft ? x : x <= -LOW.soft ? 0 : (x + LOW.soft) ** 2 / (4 * LOW.soft));
/** The posture for hand height e (leg lengths): { u: the part of the way the trunk has gone from where it stands to its
 *  bound, drop: m of the pelvis from standing }. ahead (0..1): how far the target is in front of the hips; a target not in
 *  front gets less trunk and the legs take that share of the height from the standing reach down. */
const pathAt = (e, ahead) => ({ u: ahead * smooth((STAND - e) / (STAND - TOP)), drop: LEG * (ahead * LOW.dropPer * ramp(TOP - e) + (1 - ahead) * Math.max(0, STAND - e)) });
const BOUND = REST_INCL + LOW.trunk * Math.PI / 180; // forward of vertical: the trunk as measured, its standing lean taken off

/**
 * The reach assist's hinge and drop for the hand targets of a frame. s: { at(bend, drop) -> the torso with them (and
 * sets them), need(torso) -> metres the hand that needs most is still past 0.95 of the arm (<= 0: in reach), ends: the two
 * ends of the hands' blends, each { need(torso), ahead } or null (solve.js endOf), or asked: what they asked as an earlier
 * call returned it, ahead 0..1: of the hands' points now, bow, lean0: the writer's (and the body layer's) own, low: metres
 * the Hips are already lowered from standing, cap: the most the assist may lower them, most: [hinge, drop] it may not
 * pass on this frame, or null }.
 * -> { bend, drop, spent: still short with the posture at its bounds and the trunk at its own (the reach row's "hinged at the hips as far as it goes"), short: metres a hand's point or a blend's end stays
 * out of reach whatever the posture, asked: [{ ahead, e, p: [hinge, drop], short }] what the ends ask, the lesser first }.
 */
export function lowered(s) {
	const from = incl(0, s.lean0); // the trunk as it stands without a hinge, its lean counted (it grows with the hinge from there)
	const hingeFor = hingeOf(s.lean0), [bendMost, dropMost] = s.most ?? [Infinity, Infinity], cut = p => [Math.min(bendMost, p[0]), Math.min(dropMost, p[1])];
	const onPath = ahead => e => { const p = pathAt(e, ahead); return [Math.max(0, hingeFor(from + (BOUND - from) * p.u) - s.bow), Math.min(s.cap, Math.max(0, p.drop - s.low))]; };
	const short = p => s.need(s.at(p[0], p[1])), sum = p => p[0] + p[1] / LEG;
	// what each end of the hands' blends asks: the path's posture for the points there (whatever a frame may add); the lesser first
	const asked = (s.asked ? s.asked.map(g => ({ ...g, path: onPath(g.ahead) })) : s.ends.filter(Boolean).map(end => { const path = onPath(end.ahead), g = relax(path, STAND, E_LOW, p => end.need(s.at(p[0], p[1]))); return { path, ahead: end.ahead, e: g.t, p: path(g.t), short: g.end ? g.d : 0 }; })).sort((a, b) => sum(a.p) - sum(b.p)).filter((g, i, all) => !i || g.p[0] !== all[i - 1].p[0] || g.p[1] !== all[i - 1].p[1]); // two ends that ask the same are one
	let at, r;
	if (asked.length) {
		// from the standing body to what the end that asks less asks, then to what the other asks, hinge and drop in
		// proportion along each stretch, as far as the hands' points need now (a rest end, or one in the standing body's
		// reach, asks nothing; a hand behind its blend needs less than both); points further out than both: on down the path
		const pts = [[0, 0], ...asked.map(g => g.p)], more = asked.at(-1);
		at = k => { const i = Math.min(pts.length - 2, Math.floor(k)), w = k - i, p = pts[i], q = pts[i + 1]; return cut([p[0] + (q[0] - p[0]) * w, p[1] + (q[1] - p[1]) * w]); };
		r = relax(at, 0, pts.length - 1, short, NEAR);
		if (r.d > 0 && r.all) { at = e => cut(more.path(e)); r = relax(at, more.e, E_LOW, short, NEAR); }
	} else { const path = onPath(s.ahead); at = e => cut(path(e)); r = relax(at, STAND, E_LOW, short, NEAR); } // no end out of reach, the blend's point between them is
	const [bend, drop] = at(r.t);
	s.at(bend, drop);
	return { bend, drop, spent: r.d > 0 && r.all && s.bow + bend >= hingeFor(BOUND) - 1e-6, short: Math.max(0, r.end ? r.d : 0, ...(s.asked ? [] : asked.map(g => g.short))), asked: asked.map(({ ahead, e, p, short }) => ({ ahead, e, p, short })) };
}
/** Along at(t) -> [hinge, drop] from t0 toward t1 (what the assist adds grows that way) as long as a hand is short
 *  (short(posture) > 0, metres): in each of ROUNDS rounds what it adds (rad, a drop counted per leg length) grows by GAIN
 *  per metre short, the stretches where it adds nothing passed over; a round that brings the hand no nearer ends it (the
 *  nearest it gets) where the whole of the way brings it no nearer either, one that passes the reach comes back to it;
 *  short by `near` is in reach: the body goes to where the hand is short by just that (one way for every input, not a
 *  place to stop at). -> { t, d: metres still short beyond `near`, all: at(t1) reached, end: short and no nearer by going on }. */
function relax(at, t0, t1, shortBy, near = 0) {
	const short = p => shortBy(p) - near, added = t => { const p = at(t); return p[0] + p[1] / LEG; }, all = added(t1);
	const tOf = (a, near) => { let far = t1; for (let n = 0; n < 2 * HALVES; n++) { const m = (far + near) / 2; if (added(m) >= a) far = m; else near = m; } return far; };
	let t = t0, d = short(at(t0)), sum = added(t0), stuck = false, far;
	for (let n = 0; n < ROUNDS && d > 0 && sum < all - 1e-9; n++) {
		const x = tOf(Math.min(all, sum + GAIN * d), t), dx = short(at(x));
		if (dx > d - NEARER && !((far ??= short(at(t1))) < d - NEARER)) { stuck = true; break; }
		if (dx <= 0) { // passed it: back to where the hand is just in reach, by the straight line between the two sides (a side that stays twice counts half, so both close in)
			let near = t, dn = d, far = x, df = dx, last = 0;
			for (let k = 0; k < BACK && df < -1e-9; k++) {
				const m = near + (far - near) * dn / (dn - df), dm = short(at(m));
				if (dm > 0) { near = m; dn = dm; if (last > 0) df /= 2; last = 1; } else { far = m; df = dm; if (last < 0) dn /= 2; last = -1; }
			}
			t = far; d = 0; break;
		}
		t = x; d = dx; sum = added(x);
	}
	return { t, d, all: sum >= all - 1e-9, end: d > 0 && (stuck || sum >= all - 1e-9) };
}
// E_LOW: the e at which the path's drop has passed the legs' bound. GAIN, ROUNDS: the branch point's assist added 1.4 rad
// and 0.6 m per metre short in each of 14 rounds; so does this one along its way (rad, a drop counted per leg length).
// HALVES: halvings of a search of what the assist adds (no solve). BACK: the most steps back to the reach of a round
// that passed it. NEARER: metres by which a round must bring the hand nearer to go on (and a hand in reach by less is on it).
const E_LOW = TOP - LOW.dropMost / (LEG * LOW.dropPer) - LOW.soft, GAIN = 1.4 + 0.6 / LEG, ROUNDS = 14, HALVES = 12, BACK = 8, NEARER = 1e-6;

/** Metres a hand target `t` lies past 0.95 of the arm from shoulder i of the standing body at B (no bow, lean or hip),
 *  if it lies under that shoulder's height plus 0.1 m: a target the standing body cannot reach. */
export const pastStanding = (B, t, i) => { const sh = add(B.p, qRotate(qY(B.yaw), sub(REST[i ? J.RightArm : J.LeftArm], REST[J.Hips]))); return t[1] < sh[1] + 0.1 ? len(sub(t, sh)) - 0.95 * ARM : 0; };

/** The Hips over the floor, standing height 1, of body state B. */
const highOf = B => (B.p[1] - Math.max(...B.feet.map(f => f.floor ?? 0))) / HIPS;
/** The centre of mass of pose P with a held load ({ kg, at }; BODY: the body's kilograms at this size). */
const withLoad = (P, load, body) => { const m = centreOf(P, 1); return load?.kg ? m.map((v, k) => (body * v + load.kg * load.at[k]) / (body + load.kg)) : m; };

/**
 * solve (solve.js) with the balance of a body the assist lowers: solveAt(B, U, back) solves with the pelvis `back` m back
 * along the heading (under 0: forward). The body: BODY_MASS kg (load.js; a load in kg at the rig's size). -> the pose; assist.back: how far back it went (under 0: forward, for a hand); low (on a
 * frame with a hand target the standing body cannot reach): { out: m the centre of mass lies outside the planted soles,
 * open: what the body would be if the writer left it open (no bow, lean or hip key), where its own pose leaves the centre
 * of mass more than 30 mm outside: { trunk, knee: deg, drop, back, out: m } }.
 */
export function lowBalance(B, U, solveAt) {
	// one solve: { P, arms }, arms: what makes the arms of P where solveAt left them for a later read (solve.js posed: they
	// read only its inputs); full(n): P with its arms
	const solveOne = (b, u, k, only) => { const n = { P: null, arms: null }; n.P = solveAt(b, u, k, only ?? (arms => { n.arms = arms; })); return n; };
	const full = n => { if (n.arms) { const arms = n.arms; n.arms = null; arms(); } return n.P; };
	const n0 = solveOne(B, U, 0), first = n0.P, was = U.assist?.back ?? 0;
	if (!(first.adds > 0) && !first.low && !was) return full(n0);
	const left = P => Math.max(0, P.left ?? 0), past = P => Math.max(0, left(P) - SLACK); // left: past the 0.95 of the arm the assist keeps; past: what the arm itself cannot make up
	// D: what the pelvis's place is decided on. The frame's own state, or, where the frame before's rates (solve.js) hold the
	// assist so that a hand is short, the same without those rates: the body the hands ask now (a posture for a pelvis moved
	// back differs from one for a pelvis that is not by more than a frame's rate; the frame's own pose keeps the rates)
	const D = U.assist && left(first) > NEAR ? { ...U, frames: FREE } : U;
	// one solve per place of the pelvis; read: "legs" for its legs and its hands' reach only (left, knee): its arms not
	// made; "left" for its hands' reach only: solveAt may answer that alone (no pose: made in full when it is asked for)
	const solved = new Map(D === U ? [[0, n0]] : []), posed = (b, u, k, read) => {
		let n = solved.get(k);
		if (!n || (!n.P.pos && read !== "left")) solved.set(k, (n = solveOne(b, u, k, read === "left" ? "left" : undefined)));
		return read ? n.P : full(n);
	};
	const r = posed(B, D, 0, "legs"), a = r.adds; // a: what the hands ask of the assist with the pelvis where the body layer has it
	const yawF = qRotate(qY(B.yaw), [0, 0, 1]), on = B.feet.filter(f => f.planted || f.key === undefined), feet = on.length ? on : B.feet, ref = feet.map(f => f.a).reduce(add).map(v => v / feet.length); // the midpoint of the ankles that stand or step (both of a walk, so that it moves on as a foot steps); a foot a pose key holds off the floor is none
	const ahead = P => dot(sub(withLoad(P, U.load, BODY_MASS), ref), yawF) - LOW.comAhead * LEG;
	const floor = Math.max(...B.feet.map(f => f.floor ?? 0)), knee = P => Math.min(P.pos[J.LeftLeg][1], P.pos[J.RightLeg][1]) - floor;
	const w = !B.reach?.set && B.feet.some(f => f.planted) ? smooth(a / LOW.share) * smooth((highOf(B) - LOW.stand[0]) / (LOW.stand[1] - LOW.stand[0])) * smooth(knee(r) / KNEE_UP - 1) : 0;
	let back = 0;
	const push = LOW.push * Math.min(r.assist.bend, LOW.pushHinge);
	const e0 = w > 0 ? ahead(posed(B, D, 0)) : 0;
	if (past(r) > NEAR && push > NEAR) { // hands first: forward by what the hand is short, round by round while that brings it nearer, no further than the branch point's hinge pushed the hips
		let m = 0, d = past(r);
		for (let n = 0; n < FORWARD && d > NEAR && m < push; n++) { const x = Math.min(push, m + d), dx = past(posed(B, D, -x, "left")); if (dx > d - NEARER) break; m = x; d = dx; }
		back = -m;
	}
	if (!back && e0 > 0) { // (also where forward brings a short hand no nearer) one secant step on how far ahead the centre of mass lies against how far back the pelvis goes
		const k1 = Math.min(LOW.backMost, e0 / 0.8), d1 = ahead(posed(B, D, k1)), k = d1 < e0 - 1e-9 ? Math.min(LOW.backMost, k1 * e0 / (e0 - d1)) : k1;
		back = w * k;
		// hands and knees first: a pelvis further back must not leave a hand target the posture reached (or nearly) further
		// out of reach, nor take a knee nearer the floor than KNEE_UP (or than it is without it, if that is lower)
		const reached = left(r) + 0.001, kneeOk = Math.min(knee(r), KNEE_UP) - 0.001;
		const bad = P => left(P) > reached || knee(P) < kneeOk;
		if (bad(posed(B, D, back, "legs"))) { let lo = 0, hi = back; for (let n = 0; n < 6; n++) { const m = (lo + hi) / 2; if (bad(posed(B, D, m, "legs"))) hi = m; else lo = m; } back = lo; }
	}
	if (U.assist) { // it moves on from the frame before (none: the clip's first frame) by at most backStep, the last of its way by halves; U.frames: as many frames' moves (solve.js)
		let b = was;
		for (let n = U.frames ?? 1; n > 0 && b !== back; n--) { const step = Math.min(LOW.backStep, Math.max(LOW.backStep / 8, Math.abs(back - b) / 2)); b = Math.min(b + step, Math.max(b - step, back)); }
		back = b;
	}
	const out = D === U ? posed(B, U, back) : back ? solveAt(B, U, back) : full(n0);
	out.assist.back = back;
	delete out.low; // a body that stands on its feet (not a sit or a kneel) has its low record
	if (r.low && highOf(B) >= LOW.stand[1]) out.low = lowOf(out, B, U, solveAt);
	return out;
}
/** The low record of pose P (lowBalance). */
function lowOf(P, B, U, solveAt) {
	const pts = B.feet.flatMap((f, i) => (f.planted ? cornersOf(P, i, 1).map(p => [p[0], p[2]]) : []));
	const m = withLoad(P, U.load, BODY_MASS), out = pts.length ? Math.hypot(...moveInside([m[0], m[2]], pts, 0)) : null;
	const own = Math.abs(U.bow ?? 0) > 0.01 || Math.abs(U.lean ?? 0) > 0.01 || (U.hip ?? [0, 0, 0]).some(v => Math.abs(v) > 0.01);
	if (!own || !(out > 0.03)) return { out };
	const O = lowBalance(B, { ...U, bow: 0, lean: 0, hip: [0, 0, 0], assist: null }, solveAt);
	return { out, open: { ...numbers(O, B), back: O.assist.back ?? 0, out: O.low?.out ?? null } };
}
const DEG = 180 / Math.PI, angle = (a, b) => Math.acos(Math.max(-1, Math.min(1, dot(a, b) / (len(a) * len(b) || 1))));
const KNEE0 = angle(sub(REST[J.LeftLeg], REST[J.LeftUpLeg]), sub(REST[J.LeftFoot], REST[J.LeftLeg]));
/** The trunk (deg over the standing lean), the more bent knee (deg over the rest pose's) and the drop (m) of pose P. */
function numbers(P, B) {
	const v = sub(P.pos[J.Neck], P.pos[J.Hips]), knee = [[J.LeftUpLeg, J.LeftLeg, J.LeftFoot], [J.RightUpLeg, J.RightLeg, J.RightFoot]].map(([a, b, c]) => angle(sub(P.pos[b], P.pos[a]), sub(P.pos[c], P.pos[b])) - KNEE0);
	return { trunk: (Math.atan2(Math.hypot(v[0], v[2]), v[1]) - REST_INCL) * DEG, knee: Math.max(...knee) * DEG, drop: HIPS - (P.pos[J.Hips][1] - Math.max(...B.feet.map(f => f.floor ?? 0))) };
}
