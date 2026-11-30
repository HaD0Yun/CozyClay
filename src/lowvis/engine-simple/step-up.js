// Ground that changes height is ground: on the body layer's frames each foot plant stands on the top under it
// (terrain.js) when that top is no higher over the plant before than captured people were seen to step up while
// walking, and the pelvis rises or lowers over it with their timing. A run's plant stands on a top no higher than the
// plant before (a run on a level top is the run of the floor; nobody was captured running up a step). A posture (sit,
// kneel, lie, stand) and a launch go on from the level the body stands on (spec-layers.js makes them from it), so a
// change of action changes no height. A top higher than a step, or a riser in a run's way, is not stepped onto: the
// plant stays where it was before and, where the foot is inside that prop, is told (aux.raised, pi/walk-told.mjs).
// Lengths are rig metres (size.js scales).
//
// Captured people (a public lab database, 120 frames/s; 338 steps up of 13 people onto risers of 0.04 to 0.49 leg
// lengths: flights of stairs, kerbs, stools, blocks, play equipment, from a stand and from a walk; 71 steps down of 11):
//  - forward speed: over the stride of a step up it is 1.06 + 0.03 h of the stride before (h = riser in leg lengths;
//    residual SD 0.55, R2 0.00, n 190/12 walking), as on flat ground (0.92 [0.70, 1.22], n 181/7): kept up to 0.49, so
//    the writer's path and pace stay as written (the stops seen, 24 of 29 steps, are takes of climbing play equipment);
//  - the pelvis rises from the lead foot's landing to the trail foot's: share 0.10 [0.04, 0.45] at the landing, 0.20
//    [0.12, 0.49] as the trail foot leaves (u 0.19), 0.96 [0.76, 1.00] as it lands, fastest at u 0.32 [0.18, 0.39]
//    (n 250/12); RISE below is the curve fitted to those medians;
//  - stepping down it lowers while the lead foot swings: share 0.90 [0.82, 0.99] at its landing (n 71/11);
//  - the trunk leans forward 4 + 27 h deg more at the most than before the step (SD 7.2, n 338/13);
//  - the trail foot's sole passes 0.06 leg [SD 0.034] over the top at its highest (n 147/12, steps onto one level).
// Not captured, so not made: a step onto a riser over 0.49 leg, a run up a step, hands on the top.
import { qRotate, smooth } from "./math.js";
import { LEG_LEN, TOE, SOLE } from "./solve.js";

/** Leg lengths: the highest riser captured people stepped onto while standing on their feet (44 of 338 over 0.4). */
export const STEP_MOST = 0.49;
const RISE = { a: -0.13, b: 1.23, p: 0.8 }; // the pelvis's share of a step up at u (above): smooth(((u - a) / (b - a)) ** p)
const DOWN_END = 1.25; // stepping down: smooth(u / DOWN_END) over the lead foot's swing
const TRAIL_MOST = 20; // frames: the most a rise waits for the next plant (captured landing to landing 0.75-0.85 s)
const LEAN = 27 * Math.PI / 180; // rad per leg length of riser: the trunk's extra lean at the middle of the rise
const LEAN_BODY = 2.0; // the body layer's lean that leans the Hips-Neck line by one (measured on the rig)
const CLEAR = 0.02; // m: the least a swinging sole passes over a top it steps onto or off (chosen; the captured peak is 0.06 leg)
const NUDGE = 0.12; // m: the most a plant goes along its foot to stand on one level (chosen: under half a foot)
const RISE_MOST = 0.05; // m a frame: the most a swinging foot is raised to a higher level (chosen: 1.2 m/s; the captured lead ankle's fastest is 2.0-2.6 m/s)
const HOLD_MOST = 0.35; // the most of its swing a foot that must rise over an edge first stays where it lifted (chosen)
const LEVEL = 0.02; // m: tops no further apart in height are one level

const riseAt = u => smooth(Math.max(0, (u - RISE.a) / (RISE.b - RISE.a)) ** RISE.p);
const point = (ft, k) => { const t = qRotate(ft.q, TOE); return [ft.a[0] + k * t[0], ft.a[2] + k * t[2]]; }; // along the foot: 0 ankle, 1 toe tip

/** The body actions of a body on its feet (a stand from a seat or a kneel is not one). */
export const FOOTED = new Set(["idle", "walk", "run", "push", "turn", "stand"]);
const away = v => v === "launch" || (FOOTED.has(v) && v !== "idle" && v !== "stand"); // it moves on

/** skip[f]: the prop a body next sits or lies on (list: the body layer's actions { f, verb, o }; props: the engine's),
 *  from the first of the actions on its feet that bring it there until it moves on from it: the seat it goes to is not
 *  ground to its feet. */
export function seatAhead(list, F, props) {
	const skip = [];
	list.forEach((a, i) => {
		if ((a.verb !== "sit" && a.verb !== "lie") || !props[a.o.on]) return;
		let j = i, k = i + 1;
		while (j > 0 && FOOTED.has(list[j - 1].verb)) j--;
		while (k < list.length && !away(list[k].verb)) k++;
		for (let f = list[j].f; f < (list[k]?.f ?? F); f++) skip[f] ??= a.o.on;
	});
	return skip;
}

/** The top a body that stands on `level` comes down on at floor point p (a launch's landing): one up to a step over it; 0: the floor. */
export const levelAt = (terrain, p, level, skip) => terrain(p[0], p[1], level + STEP_MOST * LEG_LEN, { skip })?.y ?? 0;

/** The plants of the frames so far, each with the level it stands on (causal: a plant reads only the plants before it). */
function plantsOf(out, mode, terrain, lift, skip) {
	const F = out.length, most = STEP_MOST * LEG_LEN, stances = [];
	for (let i = 0; i < 2; i++) for (let f = 0; f < F; f++) {
		if (!mode[f] || !out[f].feet[i].planted) continue;
		let g = f; while (g + 1 < F && mode[g + 1] && out[g + 1].feet[i].planted) g++;
		stances.push({ i, s0: f, s1: g, first: f === 0 || !mode[f - 1], run: mode[f] === 2 });
		f = g;
	}
	stances.sort((x, y) => x.s0 - y.s0 || x.i - y.i);
	const events = [], last = [null, null], up = f => Math.max(0, lift?.(f)?.[1] ?? 0); // up: the spec's own raise of the whole body on frame f
	for (const st of stances) {
		const ft = out[st.s0].feet[st.i], [ux, uz] = point(ft, 1), ul = Math.hypot(ux - ft.a[0], uz - ft.a[2]) || 1, dir = [(ux - ft.a[0]) / ul, (uz - ft.a[2]) / ul];
		const other = last[1 - st.i], from = other && !st.first ? other.level : last[st.i]?.level ?? 0, cap = from + (st.run ? LEVEL : most), o = { skip: skip[st.s0] };
		// the level under the middle of the foot, the highest top there is under its heel, middle and toe that reaches down to
		// it (the foot is inside that prop), and for a step the highest one a step high or less
		const highest = list => list.reduce((m, t) => (t && (!m || t.y > m.y) ? t : m), null);
		const at = d => { const P = k => { const [x, z] = point(ft, k); return [x + d * dir[0], z + d * dir[1]]; }, top = terrain(...P(0.5), cap, o), y = top?.y ?? 0, ks = [-0.25, 0.5, 1]; return { top, y, hi: highest(ks.map(k => terrain(...P(k), Infinity, { ...o, solid: Math.max(y, up(st.s0)) + LEVEL }))), step: st.run ? null : highest(ks.map(k => terrain(...P(k), y + most, o))) }; };
		let pick = at(0);
		const clean = q => !q.step || q.step.y <= q.y + LEVEL; // no top a step high or less under part of the foot only
		if (!clean(pick)) for (const sign of [1, -1]) { // a foot across an edge goes the least way along itself that puts it all on one level: ahead first, then back
			let n = 1; while (n <= NUDGE / 0.01 && !clean(at(sign * n * 0.01))) n++;
			if (n <= NUDGE / 0.01) { st.d = sign * n * 0.01; pick = at(st.d); break; }
		}
		st.level = pick.y; st.shift = st.d ? [st.d * dir[0], st.d * dir[1]] : null;
		st.inside = !!(pick.hi && pick.hi.y > Math.max(st.level, up(st.s0)) + LEVEL); // the spec's shift may carry it over the top
		if (st.inside) events.push({ f: st.s0, foot: st.i ? "R" : "L", prop: pick.hi.id, y: Math.max(st.level, up(st.s0)), from, on: false, high: pick.hi.y, why: st.run ? "run" : pick.hi.y > cap ? "high" : "edge" });
		else if (st.level > 0 || from > 0) events.push({ f: st.s0, foot: st.i ? "R" : "L", prop: pick.top?.id ?? null, y: st.level, from, on: true, ...(st.d ? { moved: st.d } : {}) });
		last[st.i] = st;
	}
	return { stances, events, up };
}

/** The level the body stands on after the frames so far: that of its newest plant (0: the floor, or no plant yet). */
export const levelNow = (out, mode, terrain, lift, skip) => plantsOf(out, mode, terrain, lift, skip).stances.at(-1)?.level ?? 0;

/**
 * out: the body layer's frames (in place). mode[f]: what the body layer does on frame f: 1 on its feet, 2 a run, 3 a
 * posture, 4 a launch; none: untouched. terrain: terrainOf(). lift(f): the spec's shift on frame f (air.js shiftOf; the
 * writer's own raise counts first). skip[f]: seatAhead(). drawn: what parts.js standOnParts raised (it counts first too).
 * Returns the plants on raised ground: [{ f, foot, prop, y (the level it stands on), from (the level it stepped from),
 * on (it stood on the top under it), moved? (m it went along its foot for that), high? (the top it is inside of, under
 * that top), why?: "high" | "run" | "edge" }].
 */
export function standOnTops(out, mode, terrain, lift, skip = [], drawn = null) {
	if (!terrain) return [];
	const F = out.length, { stances, events, up } = plantsOf(out, mode, terrain, lift, skip);
	if (!stances.some(s => s.level > 0 || s.shift)) return events; // flat ground: the frames stay as they are
	// the pelvis: each plant's change of level, over its own time; at once where the body layer begins and as a flight comes down
	const landed = st => st.s0 > 0 && mode[st.s0 - 1] === 4 && out[st.s0 - 1].feet.every(ft => !ft.planted);
	const share = stances.map((st, k) => {
		const d = st.level - (k ? stances[k - 1].level : 0), prev = stances.slice(0, k).findLast(s => s.i === st.i && s.s1 < st.s0);
		if (!d) return null;
		if (st.first || landed(st)) return { d, at: f => (f >= st.s0 ? 1 : 0) };
		if (d > 0) { const D = Math.max(4, Math.min(TRAIL_MOST, (stances[k + 1]?.s0 ?? st.s0 + TRAIL_MOST) - st.s0)); return { d, at: f => riseAt((f - st.s0) / D) }; }
		const t0 = prev ? prev.s1 + 1 : st.s0 - 8, D = Math.max(1, st.s0 - t0);
		return { d, at: f => smooth((f - t0) / D / DOWN_END) };
	}).filter(Boolean);
	const swingOf = (i, f) => { const a = stances.findLast(s => s.i === i && s.s1 < f), b = stances.find(s => s.i === i && s.s0 > f); return { a, b }; };
	const moveOf = (i, f) => { // where a plant moved along its foot: its stance there, its swings toward it and away from it
		const st = stances.find(s => s.i === i && s.s0 <= f && s.s1 >= f);
		if (st) return st.shift;
		const { a, b } = swingOf(i, f), e = a && b ? smooth((f - a.s1) / (b.s0 - a.s1)) : a ? 0 : 1, sa = a?.shift, sb = b?.shift;
		return sa || sb ? [(sa?.[0] ?? 0) * (1 - e) + (sb?.[0] ?? 0) * e, (sa?.[1] ?? 0) * (1 - e) + (sb?.[1] ?? 0) * e] : null;
	};
	const moved = (ft, m) => (m ? { ...ft, a: [ft.a[0] + m[0], ft.a[1], ft.a[2] + m[1]] } : ft);
	const steps = (g, i) => mode[g] === 1 || mode[g] === 2 || (mode[g] === 3 && out[g].feet[1 - i].planted); // a frame of a step of foot i: not a flight's, not a body off both feet in a posture
	const lifts = [[], []]; // per foot and swing frame: { y, floor, x, z }
	for (let i = 0; i < 2; i++) for (const a of stances.filter(q => q.i === i)) {
		const t0 = a.s1, next = stances.find(q => q.i === i && q.s0 > a.s1), stop = [...Array((next ? next.s0 : F) - t0 - 1)].findIndex((_, n) => !steps(t0 + 1 + n, i));
		const b = stop < 0 ? next : null, t1 = stop < 0 ? (next ? next.s0 : F) : t0 + 1 + stop; // a swing that ends in no plant of a step (a launch, a lie, the clip's end) keeps the level it left
		if (t1 - t0 < 2) continue;
		const ya = a.level, yb = b?.level ?? ya, cap = Math.max(ya, yb) + 0.01, at = g => moved(out[g].feet[i], moveOf(i, g)), n = t1 - t0;
		const P = g => { const G = at(Math.min(F - 1, g)); return [G.a[0], G.a[2]]; };
		const place = (g, v0) => { // the foot's floor point on frame g; going up held back by v0 of the swing (it rises first, then goes ahead), going down ahead by it (it goes ahead first, then comes down)
			if (!v0 || !b) return P(g);
			const u = (g - t0) / n, v = (yb > ya ? Math.max(0, (u - v0) / (1 - v0)) : Math.min(1, u / (1 - v0))) * n + t0, k = Math.floor(v), w = v - k, p = P(k), q = P(Math.min(t1, k + 1));
			return [p[0] + (q[0] - p[0]) * w, p[1] + (q[1] - p[1]) * w];
		};
		const tops = v0 => { // per swing frame: the highest top (up to cap) under its sole points there, and whether the foot is over the level it goes to (or comes from)
			const r = [];
			for (let g = t0 + 1; g < t1; g++) {
				const G = at(g), [x, z] = place(g, v0), dx = x - G.a[0], dz = z - G.a[2], ys = [-0.25, 0, 1].map(k => { const [px, pz] = point(G, k); return terrain(px + dx, pz + dz, cap, { skip: skip[g] })?.y ?? 0; });
				r.push({ g, top: Math.max(...ys), ys, x, z });
			}
			return r;
		};
		// the level under the swing: up, it is at the higher level by the frame its sole first passes over it; down, it leaves the
		// higher level after the frame its sole last is over it
		const baseOf = T => {
			if (yb > ya) { const uc = upAt(T); return v => ya + (yb - ya) * smooth(v / Math.min(0.6, Math.max(rise, uc))); }
			if (yb < ya) { const c = T.findLast(t => t.ys.some(y => y >= ya - 0.01)), ud = c ? (c.g - t0) / n : 0.4; const u0 = Math.min(0.6, ud); return v => ya + (yb - ya) * smooth((v - u0) / (1 - u0)); }
			return () => ya;
		};
		// what the sole must clear between two levels (on one level the gait's own swing is the floor's)
		const needs = (T, base) => T.map(t => { const G = at(t.g), v = (t.g - t0) / n, arch = Math.sqrt(Math.sin(Math.PI * v)), low = G.a[1] + base(v) + Math.min(qRotate(G.q, TOE)[1], qRotate(G.q, SOLE)[1]); return yb !== ya && t.top && !(a.inside && v < 0.25) ? Math.max(0, t.top + CLEAR * arch - low) : 0; }); // a foot that stood under a top (told) is not pulled out of it at once
		const upAt = T => { const c = T.find(t => t.ys.some(y => y >= yb - 0.01)); return c ? (c.g - t0) / n : 0.6; }; // the swing's share by which its sole is first over the level it goes up to
		const rise = Math.min(0.6, Math.max(0.25, (yb - ya) / (RISE_MOST * n))); // the least share of the swing that rise takes
		// the swing held back (or ahead) by v0: per frame the foot's raise, the floor under it and its floor point; what the
		// sole must clear is a bump that grows from the lift-off to it and falls to the landing from it
		const made = (v0, T = tops(v0)) => {
			const base = baseOf(T), need = needs(T, base), arches = T.map(t => Math.sin(Math.PI * (t.g - t0) / n));
			return T.map((t, k) => {
				let bump = 0;
				need.forEach((v, j) => { if (v > 0) bump = Math.max(bump, v * Math.min(1, arches[k] / arches[j])); });
				bump = Math.min(bump, RISE_MOST * (t.g - t0), RISE_MOST * (t1 - t.g)); // no faster than a foot is raised
				return { g: t.g, need: need[k], y: base((t.g - t0) / n) + bump, floor: a.inside && (t.g - t0) / n < 0.25 ? 0 : t.top, x: t.x, z: t.z };
			});
		};
		const fastest = S => { // the most the ankle moves in one frame of the swing S, from the plant it leaves to the plant it goes to
			let m = 0, p = [...P(t0), at(t0).a[1] + ya];
			for (const l of [...S, { g: t1, y: yb, x: P(t1)[0], z: P(t1)[1] }]) { const q = [l.x, l.z, at(Math.min(F - 1, l.g)).a[1] + l.y]; m = Math.max(m, Math.hypot(q[0] - p[0], q[1] - p[1], q[2] - p[2])); p = q; }
			return m;
		};
		let S = made(0);
		if (b && yb > ya && S.some(l => l.need > 0)) { // going up: held back until it can be over the edge by the share its rise takes
			let v0 = 0, T = tops(0);
			for (let k = 1; k <= HOLD_MOST / 0.05 && upAt(T) < rise; k++) { v0 = k * 0.05; T = tops(v0); }
			if (v0) S = made(v0, T);
		} else if (b && yb < ya) for (let k = 1; k <= HOLD_MOST / 0.05; k++) { const Q = made(k * 0.05); if (fastest(Q) < fastest(S) - 1e-9) S = Q; } // going down: as far ahead as makes its fastest frame slowest
		for (const l of S) lifts[i][l.g] = l;
	}
	const add = (f, want, did) => Math.max(0, want - up(f) - (did?.[f] ?? 0)); // what is left to raise after the spec's shift and the drawn parts
	for (let f = 0; f < F; f++) {
		if (!mode[f]) continue;
		const B = out[f];
		let off = 0, lean = 0;
		for (const s of share) { const w = s.at(f); off += s.d * w; if (s.d > 0) lean = Math.max(lean, LEAN * LEAN_BODY * s.d / LEG_LEN * 4 * w * (1 - w)); }
		const feet = B.feet.map((ft0, i) => {
			const ft = moved(ft0, moveOf(i, f)), st = ft.planted ? stances.find(s => s.i === i && s.s0 <= f && s.s1 >= f) : null, L = st ? null : lifts[i][f];
			if (!st && !L && mode[f] === 4) return ft; // in the air: air.js
			const y = add(f, st ? st.level : L ? L.y : off, drawn?.feet[i]), fl = L ? add(f, L.floor, drawn?.feet[i]) : y; // a foot off the floor with no step of its own (a body lying) goes with the pelvis
			return y || fl || L ? { ...ft, a: [L ? L.x : ft.a[0], ft.a[1] + y, L ? L.z : ft.a[2]], ...(fl ? { floor: (ft.floor ?? 0) + fl } : {}) } : ft;
		});
		const y = add(f, off, drawn?.up);
		if (y || lean || feet.some((ft, i) => ft !== B.feet[i])) out[f] = { ...B, p: [B.p[0], B.p[1] + y, B.p[2]], lean: B.lean + lean, feet };
	}
	return events;
}
