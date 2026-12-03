// A hand key's target as a place on a surface (touch.js), for engine.js: which thing the target lies on, the way its
// meeting point meets it (chosen at the key's start), and on each frame the place, the surface's turn and how far into
// the key the hand is (U.hands[i].touch, read by solve.js).
//  - The things a target can lie on: a prop it names ({on}, {prop}, {prop, face}), a body's drawn part on the joint it
//    names ({joint, of?}, {on: characterId, part} as parts.js writes it, {chest}: the chest), and for a point in the
//    body frame ([x, y, z]) or in the world ({world}) every prop that this character does not hold and that is drawn.
//    {meet} and a place on a line lie on nothing. A target on none of them keeps its wrist on the point, as before.
//  - A hold's place (its `at`, or where the hand is) is the place of its meeting point too: the keep key is held where
//    that point meets the prop on the hand's side (touch.js towardOn), and the hold turns the hand (hand-hold.js).
import { INDEX as J } from "../rig17.js";
import { MARGIN, POINTS, distTo, meetPoint, partShape, pickTouch, pointOf, propShapes, touchNow, towardOn } from "./touch.js";
import { foreAt } from "./solve.js";
import { jointFrame } from "./ride.js";
import { solveSized } from "./size.js";
import { add, len, mixV, norm, qMul, qRotate, qY, sub } from "./math.js";
import { shownAt } from "./prop-keys.js";

const HAND = [J.LeftHand, J.RightHand], ARM = [J.LeftArm, J.RightArm];
const OWN = [["LeftHand", "LeftForeArm", "LeftArm"], ["RightHand", "RightForeArm", "RightArm"]]; // a hand does not lie on its own arm
const vec = v => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
const same = (a, b) => a.prop === b.prop && a.part === b.part && a.joint === b.joint && a.of === b.of;

/** An own joint's frame as the current pass reads it (own-body.js ownPoint: the solved pose of this frame, else the last
 *  one carried with the body); final: as it ended this frame. */
function ownFrame(c, j, f, final) {
	const B = c.body[f], P = c.solved ?? solveSized(B, {}, c.s);
	if (final || c.solvedF === f || !c.prevB) return { c: P.pos[j], q: P.quat[j] };
	const turn = qY(B.yaw - c.prevB.yaw);
	return { c: add(B.p, qRotate(turn, sub(P.pos[j], c.prevB.p))), q: qMul(turn, P.quat[j]) };
}

/** The shapes target `to` of hand i of c can lie on, as a function of final (true: as they ended the frame), and
 *  whether they are in the space the pose is solved in (own body) rather than the world. env: { props, byId, figure }. */
function sourcesOf(c, i, to, f, env, keep) {
	const { props, byId } = env, look = env.figure;
	const held = !keep && Object.values(props).find(p => p.size && (p.grips ? p.grips.some(g => g.c === c && g.i === i) : p.holder === c.id && (p.hand == null || p.hand === i)));
	if (held) return { holding: held.grips?.find(g => g.c === c && g.i === i)?.point ?? held.point ?? "wrist" }; // a hand that holds something meets nothing by its target (what it holds is in it): the target is the place of the point it holds with (its hold's own place: keep)
	if (Array.isArray(to) || vec(to.world)) { // a point that names no thing: the props this character does not hold
		const mine = p => p.holder === c.id || String(p.holder ?? "").split("+").some(h => h.startsWith(`${c.id}:`));
		const free = Object.values(props).filter(p => p.size && p.shownKeys && shownAt(p, f) && !mine(p)), body = Array.isArray(to); // body: a point in the body frame is in the space the pose is solved in (engine.js target), so are the props then
		const solveSpace = ({ S, src }) => ({ S: { ...S, c: env.toBody(S.c), q: env.inv() ? qMul(env.inv(), S.q) : S.q }, src });
		return { own: body, shapes: final => free.flatMap(p => propShapes(p, c.s, final)).map(x => (body ? solveSpace(x) : x)) };
	}
	const prop = typeof to.on === "string" && props[to.on]?.size ? props[to.on] : typeof to.prop === "string" && props[to.prop]?.size && to.face ? props[to.prop] : null; // {prop} alone keeps the wrist a pad off its side (the carry it leads to reads that pad)
	if (prop) return { own: false, on: !!to.face, shapes: final => propShapes(prop, c.s, final) }; // on: {prop, face} names its face
	const joint = typeof to.joint === "string" ? J[to.joint] : to.chest ? J.Spine2 : null, o = to.joint ? (to.of ? byId[to.of] : c) : to.chest ? byId[to.chest] : null;
	if (joint == null || !o || (o === c && OWN[i].includes(to.joint))) return null;
	const own = o === c, on = !!to.chest; // a chest: on its front by its words
	return { own, on, shapes: (final, fr = f) => { const s = partShape(look, joint, own ? ownFrame(c, joint, fr, final) : jointFrame(o, joint, fr, final), o.s, c.s); return s ? [{ S: s.S, src: { ...s.src, of: own ? undefined : o.id } }] : []; } };
}

/** k.touch for hand i of c whose key k has target `to` (a pose's, a hold's blend or keep place), at the key's start
 *  (frame f): null when its wrist is the point (no surface under it and no word); else { kind, pick (touch.js
 *  pickTouch; null: a point of the hand on a point in the air), src, own, fingers (body frame) }. raw(to): the target's
 *  point as engine.js handTarget gives it (the world; the own body: the space the pose is solved in); toBody(p): a
 *  world point into that space. keep: a hold's keep place (met from where the meeting point is: no pick). */
export function keyTouch(c, i, k, to, f, env, raw, keep = false) {
	if (!to || typeof to !== "object" || to.placing) return null; // a place's target says its own point (place.js)
	if (!Array.isArray(to) && to.with !== undefined && !POINTS.includes(to.with)) throw new Error(`engine-simple: ${c.id} pose at frame ${k.by ?? k.f}: with wants ${POINTS.map(p => JSON.stringify(p)).join(", ")}, got ${JSON.stringify(to.with)}`);
	if (!Array.isArray(to) && to.fingers !== undefined && !(vec(to.fingers) && len(to.fingers) > 1e-9)) throw new Error(`engine-simple: ${c.id} pose at frame ${k.by ?? k.f}: fingers wants [x, y, z], a direction in the body frame, got ${JSON.stringify(to.fingers)}`);
	const word = !Array.isArray(to) && POINTS.includes(to.with) ? to.with : null, fingers = !Array.isArray(to) && vec(to.fingers) && len(to.fingers) > 1e-9 ? norm(to.fingers) : null;
	if (word === "wrist" && !fingers) return null;
	const src = sourcesOf(c, i, to, f, env, keep), kind = word ?? "palm";
	if (src?.holding) return (word ?? src.holding) === "wrist" && !fingers ? null : { kind: word ?? src.holding, pick: null, fingers };
	if (!src) return word || fingers ? { kind: word ?? "wrist", pick: null, fingers } : null;
	const x = raw(to), shapes = src.shapes(false);
	if (keep) { const near = shapes.reduce((a, b) => (!a || distTo(b.S, x) < distTo(a.S, x) ? b : a), null); return near && { kind, pick: null, src: near.src, own: src.own, keep: true, shapes: src.shapes }; } // a hold's place is on what it holds
	const P = c.pose ?? solveSized(c.body[f], {}, c.s), xs = src.own ? x : env.toBody(x), fw = fingers && qRotate(qY(c.body[f].yaw), fingers);
	const inSolve = !src.own && c.tilt ? shapes.map(({ S, src: o }) => ({ S: { ...S, c: env.toBody(S.c), q: qMul(c.tilt.inv, S.q) }, src: o })) : shapes; // a tilted body: picked in the space it is solved in, where its shoulder and forearm are
	const pick = pickTouch(inSolve, xs, HAND[i], kind, c.s, P.pos[ARM[i]], foreAt(i, P.pos[ARM[i]], P.quat[J.Spine2], xs, c.s), fw, src.on ? Infinity : undefined); // on: a target on its surface by its words (a face, the side of a prop, a chest)
	if (!pick) return word || fingers ? { kind: word ?? "wrist", pick: null, fingers } : null;
	return { kind, pick, src: pick.src, own: src.own, fingers, shapes: src.shapes, near: src.on ? Infinity : MARGIN, s: c.s };
}

/** A hold's keep place on frame f: the point of the held prop where the place `x` (raw) meets it from the hand's
 *  meeting point now (pose: c's last pose; the place itself where the prop's shape is not known). */
export function keepPlace(c, i, t, x, pose) {
	const S = t.shapes(false).find(s => same(s.src, t.src))?.S;
	return S && pose ? towardOn(S, x, meetPoint(pose, i, t.kind, c.s)) : x;
}

/** U.hands[i].touch of frame f for a key k with k.touch t (h: the hand's U entry with h.to set from target(); w: the
 *  key's blend): the place the meeting point goes to (h.to, in the space the pose is solved in), the surface's turn.
 *  raw(final): the target's point; toBody / dirBody: a world point / direction into the solved space. */
function frameTouch(c, i, k, t, h, f, raw, toBody, dirBody) {
	const { off, F } = pointOf(HAND[i], t.kind);
	const L0 = t.fingers && dirBody(qRotate(qY(c.body[f].yaw), t.fingers));
	h.touch = { kind: t.kind, off: t.kind === "wrist" ? null : off, F, m: null, L: L0, w: h.w ?? 1, fromD: k.fromD ?? null };
	if (!t.pick || !h.to) return;
	const S = t.shapes(false, f).find(s => same(s.src, t.src))?.S;
	if (!S) return;
	const x = raw(false), now = touchNow(t.pick, S, x), into = p => (t.own ? p : toBody(p)), dir = v => (t.own ? v : dirBody(v)), fade = fadeOf(t, S, x, c.s);
	h.to = fade >= 1 ? into(now.p) : mixV(h.to, into(now.p), fade);
	Object.assign(h.touch, { m: dir(now.m), L: L0 ?? (now.L && dir(now.L)), fade, pull: h.touch.w * fade }); // pull: how far the wrist is moved for the point (solve.js)
}
/** How far a touch holds where its target has moved off its thing since the key began (a point in the body frame or
 *  the world, a body that moves away): whole within MARGIN (times the body's scale), none past twice that, between in
 *  proportion, so the hand goes from the surface back to the point without a step. */
const fadeOf = (t, S, x, s) => { const d = distTo(S, x), near = t.near * s; return d <= near ? 1 : d >= 2 * near ? 0 : (2 * near - d) / near; };

/** The place of a touch key's meeting point as the target and its thing ended frame f (for the reach rows), in the
 *  solved space; null with no surface. */
function finalTouch(t, raw, toBody, f) {
	if (!t?.pick) return null;
	const S = t.shapes(true, f).find(s => same(s.src, t.src))?.S;
	if (!S) return null;
	const x = raw(true), p = mixV(x, touchNow(t.pick, S, x).p, fadeOf(t, S, x, t.s));
	return t.own ? p : toBody(p);
}
/** A world point into the space the pose of a body tilted T is solved in (engine.js tiltOf; none: the same point). */
export const toBody = (T, p) => (T ? add(T.pivot, qRotate(T.inv, sub(sub(p, T.shift), T.pivot))) : p);

/** U.hands[i].touch of c's key k on frame f (h: the hand's U entry, its w the key's blend): a key with a touch places
 *  its point (frameTouch); else a key that starts on a surface turns the hand from that surface's turn back to the
 *  arm's, and a place's target (place.js) puts the point of the hand that holds the prop on its place. rawOf(c, i, to,
 *  f, final): the target's point (engine.js). */
export function handTouch(c, i, k, h, f, rawOf) {
	if (k.touch) return frameTouch(c, i, k, k.touch, h, f, final => rawOf(c, i, k.to, f, final), p => toBody(c.tilt, p), v => (c.tilt ? qRotate(c.tilt.inv, v) : v));
	if (k.fromD) h.touch = { kind: "wrist", off: null, F: null, m: null, L: null, w: h.w, fromD: k.fromD }; // from a surface's turn back to the arm's
	else if (k.to?.placing && k.to.kind && k.to.kind !== "wrist") h.touch = { kind: k.to.kind, off: pointOf(HAND[i], k.to.kind).off, F: null, m: null, L: null, w: h.w, fromD: null };
}
/** After c's solve on a frame (U: its upper layer): the point of each hand that meets its target, as far as its
 *  touch pulls (c.solved.points, which reach.js measures). */
export function meetPoints(c, U) {
	if (U.hands.some(h => h.touch?.off)) c.solved.points = U.hands.map((h, i) => (h.touch?.off ? mixV(c.solved.pos[HAND[i]], meetPoint(c.solved, i, h.touch.kind, c.s), h.touch.pull ?? h.touch.w) : null));
}
/** c's reach row of frame f with each hand whose target follows its thing measured at its place on that thing's
 *  surface as it ended the frame (entry: engine.js reachEntry). */
export function touchReach(c, row, f, rawOf, entry) {
	c.U.hands.forEach((h, i) => { const t = row[i] && h.self && h.tk?.touch?.pick && finalTouch(h.tk.touch, final => rawOf(c, i, h.tk.to, f, final), p => toBody(c.tilt, p), f); if (t) row[i] = { ...row[i], ...entry(c, i, row[i].key, t) }; });
}
/** After frame f of c: what is left on each surface a hand meets once its key's blend has ended (aux.touch[who][f]:
 *  [L, R] of { off, twist, flex, ulnar (deg), on, with, key } or null), and per key the most left (c.touches, the clip's
 *  `touches`). */
export function touchLog(c, f, aux) {
	const row = c.U.hands.map((h, i) => { const t = c.solved.touched[i]; return t && h.done ? { ...t, on: touchOn(h.tk?.touch), with: h.touch.kind, key: h.key } : null; });
	if (!row.some(Boolean)) return;
	((aux.touch ??= {})[c.id] ??= [])[f] = row;
	row.forEach((e, i) => {
		if (!e || e.off == null) return;
		const k = `${i}/${e.key}`, was = (c.touches ??= new Map()).get(k);
		if (was) was.off = Math.max(was.off, e.off); else c.touches.set(k, { hand: i, from: e.key, on: e.on, with: e.with, off: e.off });
	});
}
/** The engine's notes (notes.js) for a clip, with the hand's line made true where a hand met a surface (aux.touch). */
export const touchNotes = (notes, aux) => (aux.touch ? notes.map(n => (n.startsWith("no fingers:") ? "no fingers: a hand is one box, along the forearm except where it meets a surface or holds" : n)) : notes);
/** The label of what a touch is on, for the clip's record: a prop id (with its part), or a body's joint. */
const touchOn = t => (t?.src ? (t.src.prop ? `${t.src.prop}${t.src.part ? `.${t.src.part}` : ""}` : `${t.src.of ?? "self"}.${t.src.joint}`) : null);
