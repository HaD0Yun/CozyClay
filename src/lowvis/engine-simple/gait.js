// Locomotion: every move is footsteps. A foot is either planted at a fixed world spot or swinging between two
// spots, so a planted foot cannot slide. The pelvis follows a path with a speed profile; each footstep lands where
// the pelvis will be in the middle of that foot's stance. Walk, run, turn on the spot, side / back steps, a lunge
// and gathering the feet are the same stepper with different paths and step plans.
//
// State between actions: st = { p: [x, z] pelvis ground point, yaw, feet: [L, R] of { g: [x, z], yaw } }.
import { ANKLE_HEIGHT, INDEX as J, REST } from "../rig17.js";
import { clamp, mix, qMul, qRotate, qX, qY, rad, smooth, sub, wrap } from "./math.js";
import { reachMarked } from "./leg-reach.js";
import { buildPath } from "./path.js";
import { LEG_LEN, SOLE, TOE } from "./solve.js";
import { endSplit, fitCount as fitSteps, pace, warp } from "./pace.js";
import { RUN_HIPS, WALK_CURVES, WALK_SPEED, WALK_WRIST, curve, runAt as runWith, runCurve } from "./gait-data.js";
import { WALK_STRIDE, turnOnSpot, walkStep } from "./walk-top.js";
import { footTurn } from "./foot-turn.js";

export const STAND_Y = REST[J.Hips][1] - 0.012;
const HIP_FWD = REST[J.Hips][2], FOOT_X = REST[J.LeftFoot][0], FOOT_Z = REST[J.LeftFoot][2];
const SETTLE = 3; // frames kept still at the end of a move
const GAIT = {
	// stepFrames: frames per step; sw: swing time / step time (over 1 = flight phase); base, bobA: pelvis height
	// walk: the pelvis, chest and arms follow WALK_CURVES (gait-data.js), so its own bob is 0
	walk: { stepFrames: 12, sw: 0.8, maxStride: WALK_STRIDE, lift: 0.06, base: -0.016, bobA: 0, bobPh: 0.4, lean: 0.13, heelOff: 0.8, strike: -0.3, drop: 0, pitch: 0, bow: 0, trail: 0, toe: 0, pulse: 0, heelT: 0.5, liftSkew: 0.6 },
	// run: its step rate, stance, pelvis height, lean, pelvis, chest and arms by speed from captured runs (runAt, gait-data.js)
	run: { bobA: 0, bobPh: 0.4, heelOff: 0.45, strike: -0.05, drop: 0, pitch: 0, bow: 0, trail: 0, toe: 0, pulse: 0, heelT: 0, liftSkew: 0.75 },
	// push: a low, steep lean on the balls of the feet, which trail the hips; short steps; speed pulses with each step
	push: { stepFrames: 12, sw: 0.6, maxStride: 0.4, lift: 0.02, base: 0, bobA: 0.012, bobPh: 0.4, lean: 0, heelOff: 0, strike: 0, drop: 0.27, pitch: 0.62, bow: 0.22, trail: 0.6, toe: 0.5, pulse: 0.6, heelT: 0, liftSkew: 1 },
};
const RUN_BASE = REST[J.Hips][1] - (1 - RUN_HIPS) * REST[J.LeftUpLeg][1] - STAND_Y; // the hips of a run (gait-data.js)
const runAt = v => runWith(v, GAIT.walk, GAIT.run, RUN_BASE);
const gaitAt = (kind, v) => (kind === "run" ? runAt(v) : GAIT[kind]);
const WALK_TRAIL = 0.06; // m a walking foot lands behind its standing spot, so the hips pass over the forefoot (the captured thighs reach 20 deg behind)
// The longest step of the walk, in a direction [left, ahead] of the body frame: ahead and back the walk's own
// (maxStride, on the heel and toe roll, which a back step plays in reverse); to the side as far as the two legs reach
// apart with flat feet while the hips stay at the walk's height (the side steps have no roll).
const SIDE_STEP = 2 * Math.sqrt((0.998 * LEG_LEN) ** 2 - (REST[J.LeftUpLeg][1] - 0.012 + GAIT.walk.base - ANKLE_HEIGHT) ** 2);
// A move of no length has no way: its longest step is the gait's longest, ahead.
const longestStep = ([x, z], G) => { const l = Math.hypot(x, z); return l > 1e-9 ? 1 / Math.hypot(z / l / G.maxStride, x / l / SIDE_STEP) : G.maxStride; };
// A written count of gait `kind` over L metres in direction `way` [left, ahead] (pace.js fitCount): stepFrames default
// a walk's at most 13, else the gait's own; `end`: the last two plants land on the writer's end spots.
const fitCount = (L, steps, way, { stepFrames, room, kind = "walk", how, end, G = gaitAt(kind, L * 24 / Math.max(1, room)) }) => { // a run: as its distance over its frames runs
	return fitSteps(L, steps, { sf: stepFrames ?? (kind !== "walk" ? G.stepFrames : L > 0.03 ? 13 : 11), stepFrames, room, G, gait: kind, how, longest: longestStep(way, G), end: !!end });
};
// What the plants onto the `end` spots of a move of gait `kind` in direction `way` did on the floor (pace.js endSplit),
// against the feet at home ([left, ahead] of the pelvis spot) stepping the gait's longest that way.
const endsTold = (ends, way, kind, G = GAIT[kind]) => endSplit(ends, kind, longestStep(way, G), G, Math.hypot(...way) > 1e-9 ? way : [0, 1], [[FOOT_X, FOOT_Z], [-FOOT_X, FOOT_Z]], [0, HIP_FWD]);
const KEYS = Object.keys(GAIT.walk).filter(k => !["stepFrames", "maxStride"].includes(k));
const blend = ([r, p], v = 0) => { const R = r ? runAt(v) : GAIT.walk; return Object.fromEntries(KEYS.map(k => [k, GAIT.walk[k] + r * (R[k] - GAIT.walk[k]) + p * (GAIT.push[k] - GAIT.walk[k])])); };

const dir2 = yaw => [Math.sin(yaw), Math.cos(yaw)];
const dist2 = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const mix2 = (a, b, t) => [mix(a[0], b[0], t), mix(a[1], b[1], t)];
const yawTo = (a, b) => Math.atan2(b[0] - a[0], b[1] - a[1]);
/** Rest hand position in the pelvis frame, relative to the Hips joint (s = 1 left, -1 right). */
export const hang = s => [s * 0.22, -0.13, 0.02];
/** Ground point under the ankle of foot s when the pelvis ground point is c and the heading is yaw. */
export const home = (c, yaw, s) => { const [sn, cs] = dir2(yaw); return [c[0] + s * FOOT_X * cs + FOOT_Z * sn, c[1] - s * FOOT_X * sn + FOOT_Z * cs]; };

/** Ankle position and foot rotation. Toes down (pitch > 0) pivots on the toe tip, toes up pivots on the heel. */
export function footPose(g, lift, yaw, pitch) {
	const q = qMul(qY(yaw), qX(pitch)), [sn, cs] = dir2(yaw);
	const pivot = pitch > 0 ? [g[0] + sn * TOE[2], lift, g[1] + cs * TOE[2]] : [g[0], lift, g[1]];
	return { a: sub(pivot, qRotate(q, pitch > 0 ? TOE : SOLE)), q };
}

/** Standing body state on the state's feet. */
export function standB(st) {
	const [sn, cs] = dir2(st.yaw);
	return {
		p: [st.p[0] + sn * HIP_FWD, STAND_Y, st.p[1] + cs * HIP_FWD], q: qY(st.yaw), yaw: st.yaw, lean: 0, twist: 0,
		feet: st.feet.map(f => ({ ...footPose(f.g, 0, f.yaw, 0), planted: true })), hands: [hang(1), hang(-1)],
	};
}
export const hold = (st, n) => Array.from({ length: Math.max(0, n) }, () => st.lastB ? { ...st.lastB, p: st.lastB.p.slice() } : standB(st));

/** Plays a step plan [{ t0, dur, stepT, side }] over T frames along posAt(t) / yawAt(t). mixAt(t) is [run, push] weights (0, 0 = walk).
 *  pivot (rad; travel, where the body turns as it walks): a planted foot points no further than that from the way the
 *  pelvis faces (foot-turn.js). */
function stepper(st, T, plan, posAt, yawAt, mixAt, pivot = 0) {
	const swings = [[], []], cur = st.feet.map(f => ({ g: f.g.slice(), yaw: f.yaw })), turn = pivot ? footTurn(yawAt, T, pivot) : null;
	const speed = t => dist2(posAt(t + 0.5), posAt(t - 0.5)) * 24;
	// a move mostly backward plays the captured walk in reverse: the feet roll the other way, a foot lands where the
	// forward walk lifts it (phase 1 - sw / 2) and the phase runs back. Backward = what the pelvis covers frame by frame
	// in the way the body faces then (a path that turns to face its way, as a chain does, is never backward)
	let fw = 0, sd = 0;
	for (let t = 0; t < T; t++) { const a = posAt(t), b = posAt(t + 1), [ys, yc] = dir2(yawAt(t + 0.5)), dx = b[0] - a[0], dz = b[1] - a[1]; fw += dx * ys + dz * yc; sd += Math.abs(dx * yc - dz * ys); }
	const back = fw < -sd;
	plan.forEach((s, k) => {
		const nxt = plan[k + 2], tau = s.tau ?? (nxt ? (s.t0 + s.dur + nxt.t0) / 2 : T), yaw = yawAt(tau), [sn, cs] = dir2(yaw);
		const [mr, mp] = mixAt(tau), c = posAt(tau), from = cur[s.side];
		const trail = blend([mr, mp]).trail + WALK_TRAIL * clamp(1 - mr - mp) * clamp(speed(tau) / 0.6); // only while walking: the steps that stop land home
		const o = s.off ?? [0, 0], h = home([c[0] - sn * trail, c[1] - cs * trail], yaw, s.side ? -1 : 1); // off: [left, forward] from the home spot
		const to = { g: [h[0] + o[0] * cs + o[1] * sn, h[1] - o[0] * sn + o[1] * cs], yaw: from.yaw + wrap(yaw - from.yaw) }, d = dist2(from.g, to.g);
		// sf: how much heel-toe roll a forward step gets, sb: a step of a backward move (the roll in reverse); small and side steps stay flat
		const ahead = ((to.g[0] - from.g[0]) * sn + (to.g[1] - from.g[1]) * cs) / 0.5;
		// reach: a foot stands no further from the pelvis than a steady pace of its gait puts it. A plant stays in the air
		// until the pelvis comes that near, before that foot's next lift (the end of a fast move stops the pelvis behind the
		// last plants); a standing foot lifts once the pelvis has left it that far behind (a move that starts at speed),
		// plus how far behind the gait whose step that frame belongs to trails its feet (a push: 0.6 m)
		let t0 = s.t0, t1 = s.t0 + s.dur;
		if (s.reach != null) {
			const lim = Math.min(T - 1, plan[k + 2]?.t0 ?? T), was = swings[s.side].at(-1)?.t1 ?? 0, spot = t => home(posAt(t), yawAt(t), s.side ? -1 : 1), // ahead: along the way the body faces as the plant lands; where it turns as it walks (way), along the pelvis' way
				way = t => { const a = posAt(t - 0.5), b = posAt(t + 0.5), l = dist2(a, b); return turn && l > 1e-9 ? [(b[0] - a[0]) / l, (b[1] - a[1]) / l] : [sn, cs]; };
			const ahead = t => { const h = spot(t), [wx, wz] = way(t); return (to.g[0] - h[0]) * wx + (to.g[1] - h[1]) * wz; }, behind = t => { const h = spot(t), a = posAt(t - 0.5), b = posAt(t + 0.5), l = dist2(a, b), g = turn ? turn.turned(from, t).g : from.g; return l > 1e-9 ? ((h[0] - g[0]) * (b[0] - a[0]) + (h[1] - g[1]) * (b[1] - a[1])) / l : 0; }; // along the pelvis' way
			const aft = t => s.reach + Math.max(s.lag, (plan.findLast(p => p.t0 <= t) ?? s).lag);
			while (t1 + 1 <= lim && ahead(t1) > s.reach) t1 += 1;
			while (t0 - 1 >= was && behind(Math.ceil(t0) - 1) > aft(Math.ceil(t0) - 1)) t0 -= 1;
		}
		// from, sf (and land): where the body turns as it walks, as the foot lifts and lands then (foot-turn.js)
		swings[s.side].push({ t0, t1, ...((t1 !== s.t0 + s.dur || t0 !== s.t0) && { T: s.stepT }), to, d, ...(turn ? turn.step(from, to, t0, t1, !nxt, clamp(ahead)) : { from, sf: clamp(ahead) }), sb: back ? clamp(-ahead) : 0, ...(s.off && { home: h }) });
		if (!s.past) cur[s.side] = to; // a step past the move's end (travel `onward`) only places the plants before it
	});
	if (plan.length) swings[plan.at(-1).side].at(-1).fin = true; // the last plant of the move: it lands under the stopped pelvis
	const frames = [], was = [0, 0];
	// gait-cycle phase from the heel strikes of the plan (0 = left strike, 0.5 = right strike), run back in a backward move
	const strikes = plan.map(s => ({ t: s.t0 + s.dur, side: s.side, stepT: s.stepT }));
	const phaseAt = t => { const s = strikes[Math.max(0, strikes.findLastIndex(x => x.t <= t))], ph = s ? ((s.side ? 0.5 : 0) + 0.5 * (t - s.t) / s.stepT + 2) % 1 : 0; return back ? (2 - GAIT.walk.sw / 2 - ph) % 1 : ph; };
	// grown: the sway follows the walking share; a move that begins the clip (st.full) sways at full size from its first
	// frame, which has no frame before it to jump from, until its walking share is whole
	for (let t = 0, grown = !st.full; t < T; t++) {
		const [r, pw] = mixAt(t), v = speed(t), P = blend([r, pw], v), yaw = yawAt(t), c = posAt(t), [sn, cs] = dir2(yaw);
		const feet = swings.map((list, side) => {
			const sw = list.find(s => t >= s.t0 && t < s.t1);
			if (sw) {
				const u = (t - sw.t0) / (sw.t1 - sw.t0), e = mix(0.4 * u + 0.6 * smooth(u), u ** 1.4, r); // a run foot trails, then snaps forward
				const lift = (0.025 + P.lift * clamp(sw.d / 0.5)) * Math.sin(Math.PI * u ** P.liftSkew) ** 1.6 * smooth(u / 0.3); // eased lift-off: no knee pop on the first frame
				was[side] = 0;
				// a back step: off the heel, onto the toe; the last plant lands flat (a forward first step has no heel-off before it: this in reverse)
				const roll = (sw.land ? mix((sw.t0 < 2 ? 0 : P.heelOff) * sw.sf, (pw ? 0 : P.strike) * sw.land.sf, smooth(u)) : mix(sw.t0 < 2 ? 0 : P.heelOff, pw ? 0 : P.strike, smooth(u)) * sw.sf) + mix(sw.t0 < 2 || pw ? 0 : P.strike, sw.fin ? 0 : P.heelOff, smooth(u)) * sw.sb;
				return { ...footPose(mix2(sw.from.g, (sw.land?.to ?? sw.to).g, e), lift, mix(sw.from.yaw, (sw.land?.to ?? sw.to).yaw, smooth(u)), Math.max(P.toe, roll)), planted: false }; // the first step has no heel-off before it; land.to: as it lands (foot-turn.js)
			}
			const last = list.findLast(s => s.t1 <= t), next = list.find(s => s.t0 > t), stood = last ? last.to : st.feet[side], at = turn ? turn.stand(stood, last, t) : stood;
			// heel strike rolls off, the foot lies flat for at least one frame, then the heel lifts before the next step
			const stance = (next ? next.t0 : Infinity) - (last ? last.t1 : -Infinity), on = Math.min(2, 0.4 * stance), off = Math.max(Math.min(4, 0.4 * stance), next ? Math.min(P.heelT * (next.T ?? (next.t1 - next.t0) / P.sw), 0.6 * stance) : 0);
			let pitch = 0;
			if (last && t - last.t1 < on) pitch = P.strike * (last.land ? last.land.sf : last.sf) * (1 - (t - last.t1) / on);
			if (next && next.t0 - t < off) { const h = 1 - (next.t0 - t) / off; pitch = P.heelOff * next.sf * (P.heelT ? h * h : smooth(h)); } // a walking heel rises slowly, then quickly
			if (last?.sb && !last.fin) { const offL = Math.max(Math.min(4, 0.4 * stance), Math.min(P.heelT * (last.T ?? (last.t1 - last.t0) / P.sw), 0.6 * stance)), h = 1 - (t - last.t1) / offL; if (h > 0) pitch = P.heelOff * last.sb * (P.heelT ? h * h : smooth(h)); } // a back step: the heel rise in reverse, the heel comes down
			if (next?.sb && next.t0 - t < on) pitch = P.strike * next.sb * (1 - (next.t0 - t) / on); // and the heel strike in reverse: it rocks onto the heel to lift
			if (pw > 0 && pitch >= 0) pitch = Math.max(pitch, P.toe); // pushing: on the balls of the feet
			if (pitch * was[side] < 0) pitch = 0; // between rolling on the heel and on the toe the foot is flat for a frame
			was[side] = pitch;
			return { ...footPose(at.g, 0, at.yaw, pitch), planted: true };
		});
		const act = clamp(v / 0.6), acc = (speed(t + 1) - speed(t - 1)) * 12;
		const step = plan.findLast(s => s.t0 <= t), ph = step ? (t - step.t0) / step.stepT : 0;
		// w: +1 left foot ahead, -1 right foot ahead
		const w = clamp(((feet[0].a[0] - feet[1].a[0]) * sn + (feet[0].a[2] - feet[1].a[2]) * cs) / 0.35, -1, 1) * act;
		// the walking and the running share of this frame follow the captured curves (a run's at its speed); a walk's arms
		// swing with the speed
		const gw = act * clamp(1 - r - pw), gr = act * clamp(r), gl = gw + gr, ga = gw * clamp(v / WALK_SPEED, 0.4, 1.4), cy = strikes.length ? phaseAt(t) : 0;
		// by the moving share, so the sway grows from a stand and dies into one
		const C = n => (gr ? (grown ? 1 : 1 / gl) * ((WALK_CURVES[n] ? gw * curve(WALK_CURVES[n], cy) : 0) + gr * runCurve(n, v, cy)) : (grown ? gw : gw ? 1 : 0) * curve(WALK_CURVES[n], cy)); if (gl >= 1) grown = true;
		const lean = act * P.lean + clamp(0.05 * acc, -0.12, 0.12) * (1 - pw) + (gr && rad(C("lean")));
		const side = C("side"), surge = C("surge");
		frames.push({
			p: [c[0] + sn * (HIP_FWD + surge) + cs * side, STAND_Y - P.drop + act * (P.base + P.bobA * Math.cos(2 * Math.PI * (ph - P.bobPh))) + C("height"), c[1] + cs * (HIP_FWD + surge) - sn * side],
			q: qMul(qY(yaw - rad(C("pelvisYaw"))), qX(0.35 * lean + P.pitch)), yaw, lean: 0.65 * lean + P.bow, twist: -rad(C("chestYaw") - C("pelvisYaw")), feet,
			roll: rad(C("pelvisList")), rollChest: rad(C("chestList")),
			hands: [1, -1].map(s => {
				const hp = s > 0 ? cy : (cy + 0.5) % 1; // the right hand mirrors the left half a cycle later
				// a running hand: its captured mean against the walkers' (the arm bent and held up), and its swing
				const H = (n, i) => (ga ? ga * curve(WALK_CURVES[n], hp) : 0) + (gr && gr * (runCurve(n, v, hp) + runCurve(n, v) - WALK_WRIST[i]));
				return [s * (0.22 + H("wristX", 0)), -0.13 + 0.03 * Math.abs(w) * (1 - act * (1 - pw)) * (1 - r) + H("wristY", 1), 0.02 + H("wristZ", 2)];
			}),
			...(gl > 0 && { swingZ: swingZ(ga, gr, v) }), // how far the free hands swing fore and aft (held-swing.js)
		});
	}
	// lands: every plant as it lands, in order: its ankle, the other ankle (in the air: where it last landed), the hips, and
	// on an off spot where it would be at home
	const lastAt = st.feet.map(f => f.g), lands = swings.flatMap((list, side) => list.map(s => {
		const B = frames[clamp(Math.ceil(s.t1), 0, T - 1)], a = B.feet[side].a, o = B.feet[1 - side], dx = a[0] - s.to.g[0], dz = a[2] - s.to.g[1];
		return { side, t: s.t1, g: [a[0], a[2]], other: o.planted ? [o.a[0], o.a[2]] : null, hip: [B.p[0], B.p[2]], ...(s.home && { home: [s.home[0] + dx, s.home[1] + dz] }) };
	})).sort((x, y) => x.t - y.t).map(e => { e.other ??= lastAt[1 - e.side]; lastAt[e.side] = e.g; return e; });
	return { frames, st: { p: posAt(T), yaw: yawAt(T), feet: cur }, lands };
}

/** The least and the most of the fore-aft part of a hand's swing in a gait frame (the wristZ of the hands' H above
 *  without its mean) over 8 phases of the cycle: how far the free hand swings behind and ahead of its mean (m). */
function swingZ(ga, gr, v) {
	const z = Array.from({ length: 8 }, (_, j) => (ga ? ga * curve(WALK_CURVES.wristZ, j / 8) : 0) + (gr && gr * runCurve("wristZ", v, j / 8)));
	return [Math.min(...z), Math.max(...z)];
}

function firstSide(st, D, dyaw) {
	const off = [1, -1].map((s, i) => dist2(st.feet[i].g, home(st.p, st.yaw, s)));
	if (Math.abs(off[0] - off[1]) > 0.02) return off[0] > off[1] ? 0 : 1;
	if (Math.abs(dyaw) > 0.05) return dyaw > 0 ? 0 : 1;
	const lat = D[0] * Math.cos(st.yaw) - D[1] * Math.sin(st.yaw);
	return lat < -0.05 ? 1 : 0;
}

/** Steps without following a path: turn on the spot, short / side / back moves, a lunge (steps: 1), feet together.
 *  first: "L" | "R" foot that starts; end: { L: [left, forward], R: [...] } final foot offsets (a split finish);
 *  stepFrames: frames per step; ease: name of the curve the pelvis follows ("in" = each step longer than the last). */
export function shuffle(st, N, { to = st.p, yaw = st.yaw, steps, burst, first, end, stepFrames, ease: curve } = {}) {
	const dyaw = wrap(yaw - st.yaw), D = [to[0] - st.p[0], to[1] - st.p[1]], L = Math.hypot(D[0], D[1]);
	const still = L < 0.03 && Math.abs(dyaw) < 0.05;
	const away = [1, -1].filter((s, i) => dist2(st.feet[i].g, home(st.p, st.yaw, s)) > 0.02).length;
	const [ys, yc] = dir2(yaw), side = first ? (first === "R" ? 1 : 0) : firstSide(st, D, dyaw);
	const way = [D[0] * yc - D[1] * ys, D[0] * ys + D[1] * yc], fit = steps >= 2 && N >= 4 ? fitCount(L, steps, way, { stepFrames, room: N - SETTLE, how: { ease: curve, burst }, end }) : null;
	const n = fit?.n ?? steps ?? (still ? away : Math.max(2, Math.ceil(L / 0.4) + 1, Math.ceil(Math.abs(dyaw) / rad(45)) + 1));
	if (!n || N < 4) return { frames: hold(st, N), st, plants: 0 };
	const sw = GAIT.walk.sw, stepT = fit?.stepT ?? Math.min(stepFrames ?? (L > 0.03 ? 13 : 11), (N - SETTLE) / (n - 1 + sw)), Tm = (n - 1 + sw) * stepT;
	const use = Math.min(N, Math.ceil(Tm + SETTLE)), ease = pace(Tm, stepT, { ease: curve, burst }, GAIT.walk);
	const plan = Array.from({ length: n }, (_, k) => ({ t0: k * stepT, dur: sw * stepT, stepT, side: (side + k) % 2 }));
	if (end) for (const s of plan.slice(-2)) s.off = end[s.side ? "R" : "L"] ?? [0, 0]; // the last step of each foot lands off its home spot
	const r = stepper(st, use, plan, t => mix2(st.p, to, ease(t)), t => st.yaw + dyaw * smooth(t / Tm), () => [0, 0]);
	const split = end ? endsTold(r.lands, way, "walk") : null; // its steps are a walk's
	return { frames: [...r.frames, ...hold(r.st, N - use)], st: r.st, told: fit && (fit.told || split) ? { ...fit.info, split } : null, split, plants: n };
}

const turnFrames = (d, N) => Math.min(N >> 1, Math.round(6 + 10 * Math.abs(d) / (Math.PI / 2)));

/** Walk / run chain along a curved path: segs = [{ kind, to, heading, N }]. Stops at the end of the last one, unless
 *  the last one is `onward` (spec-layers.js: the next body action starts from the speed the body has): then it hands
 *  its speed on, with no slow-down, no step that closes the feet and no still frames: its last plant lands where the
 *  hips are on its last frame, the middle of its stance, and the other foot swings on. */
function travel(st, segs) {
	segs = segs.map(s => ({ ...s }));
	const out = [], n = segs.length, last = segs[n - 1];
	const all = [st.p, ...segs.map(s => s.to)];
	// direction of leg i of the route; a leg of no length (push in place, feet together) takes the nearest real one
	const legYaw = i => { for (let k = 0; k < n; k++) for (const j of [i + k, i - k]) if (j >= 0 && j < n && dist2(all[j], all[j + 1]) > 0.02) return yawTo(all[j], all[j + 1]); return st.yaw; };
	// a turn on the spot takes frames from the walk; under 4 frames (a step and the stop) for either, the body turns as it
	// walks. It takes them only while the frames left still hold the leg it turns for at a walk (walkFrames), and for a
	// push (its low stance does not turn as it goes); else the body turns over as many frames (kA first, kB at the end)
	// while it walks, the path leaving (arriving) along its way, so the move keeps all its frames and goes at the speed
	// its distance and frames give; its planted feet turn with it (stepper `pivot`)
	let d0 = wrap(legYaw(0) - st.yaw), turnA = null, kA = 10, kB = 10, eB = 0, Na = Math.abs(d0) > rad(100) ? turnFrames(d0, segs[0].N) : 0, away = null; // away: the turn it makes as it walks
	if (Na >= 4 && !turnOnSpot(segs[0], dist2(all[0], all[1]), Na)) { kA = Na; Na = 0; away = d0; d0 = 0; }
	if (Na >= 4) { // facing away: turn on the spot first
		const r = shuffle(st, Na, { yaw: st.yaw + d0 });
		out.push(...r.frames); st = r.st; segs[0].N -= Na; turnA = { when: "first", plants: r.plants, frames: Na };
	}
	if (Na) d0 = 0;
	const pts = [st.p, ...segs.map(s => s.to)], yl = legYaw(n - 1);
	let post = null, Nb = 0, endDir = dir2(yl);
	if (last.heading != null) {
		if (Math.abs(wrap(last.heading - yl)) > rad(100)) { Nb = turnFrames(wrap(last.heading - yl), last.N); if (Nb >= 4 && turnOnSpot(last, dist2(all[n - 1], all[n]), Nb)) { post = last.heading; last.N -= Nb; } else { if (Nb >= 4) { kB = Nb; eB = SETTLE; } Nb = 0; } } // eB: turned by the still frames of the stop
		else endDir = dir2(last.heading);
	}
	const dirs = pts.map((p, i) => {
		if (i === 0) return dir2(Math.abs(d0) < rad(8) ? legYaw(0) : st.yaw);
		if (i === n) return endDir;
		return dir2(segs[i - 1].heading ?? (dist2(pts[i - 1], pts[i + 1]) > 0.02 ? yawTo(pts[i - 1], pts[i + 1]) : legYaw(i)));
	});
	const path = buildPath(pts, dirs), lens = segs.map((_, i) => path.segEnd[i] - (i ? path.segEnd[i - 1] : 0));
	const on = !!last.onward && post == null && last.steps == null && lens[n - 1] > 0.02; // a turn on the spot at the end stops it; a move of no length (a push in place) has no speed to hand on
	let side = segs[0].first ? (segs[0].first === "R" ? 1 : 0) : firstSide(st, [pts[1][0] - pts[0][0], pts[1][1] - pts[0][1]], away ?? d0);
	segs.forEach((s, i) => {
		const end = i === n - 1 && !on;
		// a walk or a run takes the captured step length for its speed, plus the step that closes the feet at a stop
		const steady = (a, b) => lens[i] / Math.max(1, s.N - (i === 0 ? Math.min(a, s.N / 3) / 2 : 0) - (end ? Math.min(b, s.N / 3) / 2 : 0)) * 24; // speed between speeding up and slowing down
		const vSteady = steady(12, 12), G = s.G = gaitAt(s.kind, vSteady);
		let k = Math.max(end ? 2 : 1, s.kind === "push" ? Math.round(s.N / G.stepFrames) : Math.round(lens[i] / (s.kind === "walk" ? walkStep(vSteady, G.maxStride) : G.step)) + (end ? 1 : 0));
		s.use = s.N;
		if (s.steps != null) { // a written count (a single action, so it ends here): its steps at stepFrames each, then it stands
			const fit = fitCount(lens[i], s.steps, [0, 1], { stepFrames: s.stepFrames, room: s.N - SETTLE, kind: s.kind, how: s, end: post == null && s.end, G });
			k = fit.n; s.stepT = fit.stepT; s.fit = fit; s.use = Math.min(s.N, Math.ceil((k - 1 + G.sw) * fit.stepT + SETTLE));
		} else if (lens[i] / k > (G.step ?? G.maxStride)) k = Math.ceil(lens[i] / (G.step ?? G.maxStride)) + (end ? 1 : 0); // a run: its speed's own step
		else if (end && lens[i] / k < 0.3) { k = Math.max(2, Math.ceil(lens[i] / 0.45) + 1); s.use = Math.min(s.N, Math.round(k * 13)); } // too slow: arrive early, then stand
		if (on && i === n - 1) { // handed on: its steps fill it to the middle of the last stance, each as long as its speed's own, at most the gait's longest
			const most = G.step ?? G.maxStride, own = s.kind === "push" ? lens[i] / Math.max(1, s.N / G.stepFrames) : s.kind === "walk" ? walkStep(vSteady, G.maxStride) : most;
			k = Math.max(1, Math.round(lens[i] / own - G.sw / 2), Math.ceil(lens[i] / most - G.sw / 2 - 1e-9));
		}
		s.k = k;
	});
	// the speed at a joint of two legs: the slower leg's mean, so neither leg goes faster than its own for the other's
	const vb = i => (i >= n && on ? null : i <= 0 || i >= n ? 0 : Math.min(lens[i - 1] / segs[i - 1].use, lens[i] / segs[i].use)); // null: it leaves at its steady speed (pace.js warp)
	const S = [0], plan = [];
	segs.forEach((s, i) => {
		const G = s.G, F0 = S.length - 1, base = S.at(-1);
		const stepT = s.stepT ?? (i === n - 1 ? (on ? Math.max(1, s.use - 1) / (s.k + G.sw / 2) : Math.max(1, s.use - SETTLE) / (s.k - 1 + G.sw)) : s.use / s.k), pulse = t => 1 + G.pulse * Math.cos(2 * Math.PI * (t / stepT - 0.5 * G.sw));
		// a counted walk (alone in its chain) has its hips arrive as its last foot lands, at the pace its count was fitted to
		const u = s.fit && pace((s.k - 1 + G.sw) * stepT, stepT, s, G), w = u ? Array.from({ length: s.use + 1 }, (_, t) => lens[i] * u(t)) : warp(s.use, lens[i], vb(i), vb(i + 1), pulse);
		for (let j = 0; j < s.k; j++, side ^= 1) plan.push({ t0: F0 + j * stepT, dur: G.sw * stepT, stepT, side, reach: (G.step ?? G.maxStride) * (1 - G.sw / 2) + 0.05, lag: G.trail + (s.kind === "walk" ? WALK_TRAIL : 0) });
		if (on && i === n - 1) plan.at(-1).tau = F0 + s.use - 1; // handed on: the last plant is under the hips on the last frame, the middle of its stance
		for (let t = 1; t <= s.use; t++) S.push(base + w[t]);
		s.F0 = F0;
	});
	if (on) for (let j = 0; j < 2; j++) { const { tau, ...p } = plan.at(-1); plan.push({ ...p, t0: p.t0 + p.stepT, side: p.side ^ 1, past: true }); } // the steps after it: the other foot swings on, and the plants before land in the middle of their stance
	if (last.end && post == null) for (const s of plan.slice(-2)) s.off = last.end[s.side ? "R" : "L"] ?? [0, 0]; // the last step of each foot lands off its home spot
	const Tm = S.length - 1, tab = (A, t) => { t = clamp(t, 0, Tm); const i = Math.min(Tm - 1, Math.floor(t)); return mix(A[i], A[i + 1], t - i); };
	let prev = st.yaw - wrap(st.yaw - path.yaw(0));
	const yawRaw = S.map(s => (prev += wrap(path.yaw(s) - prev)));
	const dStart = st.yaw - yawRaw[0], dEnd = post == null && last.heading != null ? wrap(last.heading - yawRaw[Tm]) : 0;
	const yawTab = yawRaw.map((y, t) => y + dStart * (1 - smooth(t / kA)) + dEnd * smooth((t - (Tm - (on ? 0 : eB) - kB)) / kB));
	const kindAt = t => segs.findLast(s => s.F0 <= Math.max(0, t)).kind;
	const share = (kind, t, half) => { let a = 0; for (let d = -half; d <= half; d++) a += kindAt(t + d) === kind; return a / (2 * half + 1); };
	// 45 deg: where it turns as it walks, a planted foot points no further from the pelvis (a turn on the spot takes a plant per 45 deg, shuffle)
	let r = stepper(st, Tm, plan, t => path.at(tab(S, t)), t => tab(yawTab, t), t => [share("run", t, 5), share("push", t - 9, 9)], away != null || eB ? rad(45) : 0); // the push posture comes on after its beat starts and goes after it ends
	out.push(...reachMarked(r.frames)); // a walk's or run's feet in reach over the frames around (leg-reach.js)
	const rest = last.N - last.use;
	const turns = [turnA];
	let split = post == null && last.end ? endsTold(r.lands, [0, 1], last.kind, last.G) : null; // the end spots, as the path steps onto them
	if (post != null) { r = shuffle(r.st, Nb + rest, { yaw: post, end: last.end }); out.push(...r.frames); turns.push({ when: "at the end", plants: r.plants, frames: Nb }); split = r.split && { ...r.split, turn: true }; }
	else out.push(...hold(r.st, rest));
	// a counted walk tells how it differs from what was written, its end spots, and the turns on the spot added to it
	const f = last.fit, told = f && (f.told || split || turns.some(Boolean)) ? { ...f.info, split, stepsRoom: f.info.room, room: f.info.room + Nb + (turnA?.frames ?? 0), turns: turns.filter(Boolean) } : null;
	return { frames: out, st: r.st, told };
}

// One walk / run action or a chain of them. A single short, `facing`, lunge (steps: 1) or no-step move is a shuffle,
// and so is one of under 4 frames (it stands); a counted walk takes the path as any walk does. `first` and `end` only
// choose the first foot and where the last steps land: they do not change how it walks. told: how a written count or
// stepFrames differs from what was walked, and (as) why a run stepped as a walk: its facing, or under 0.5 m of the rig.
export function locomote(st, segs) {
	const s = segs[0], near = dist2(st.p, s.to) < 0.5;
	if (segs.length === 1 && (s.N < 4 || s.kind !== "push" && (s.facing != null || s.steps < 2 || near))) {
		const r = shuffle(st, s.N, { to: s.to, yaw: s.facing ?? s.heading ?? st.yaw, steps: s.steps, burst: s.burst, first: s.first, end: s.end, stepFrames: s.stepFrames, ease: s.ease });
		return r.told ? { ...r, told: { ...r.told, as: { facing: s.facing != null, under: near ? 0.5 : null } } } : r;
	}
	return travel(st, segs);
}
