// Box previs (src/scene-form.js): how a capsule figure (box person) meets the set along its root path. No three.js here:
// the Studio hands in surfaceBelow(x, z, fromY) -> { y, id } | null, the highest drawn surface under (x, z) below fromY
// (an object's id, or id null for the floor), and every answer here is a fact for the receipt (rule 6), never a fix.

/** Where a probe for the surface a posture rests on starts, in metres over the floor: under a seated hip, over a bed. */
export const REST_PROBE = Object.freeze({ sit: 0.9, lie: 1.2 });
/** A drawn surface higher than this under a standing or walking figure is something it stands in or walks through. */
export const OBSTACLE_TOP = 0.3;
/** Steps along a leg of the path at which the set is probed, in metres. */
const STEP = 0.25;
/** A move shorter than this is a shuffle in place, not travel. */
const TRAVEL = 0.3;
const r2 = v => Math.round(v * 100) / 100;

/** The height a figure in `posture` rests at over (x, z): the surface under it (sit, lie) or the floor (stand). */
export function restHeight(posture, x, z, surfaceBelow) {
	const probe = REST_PROBE[posture];
	if (!probe || typeof surfaceBelow !== "function") return { y: 0, on: null };
	const hit = surfaceBelow(x, z, probe);
	return hit && hit.y > 0.02 ? { y: r2(hit.y), on: hit.id ?? null } : { y: 0, on: null };
}

/**
 * The facts of one leg of a box person's path, from pin `from` to pin `to` ({ frame, x, z }), held in `posture` (the
 * posture in force while it travels): travel while sitting or lying, and the objects a standing figure crosses. The
 * last metre before a pin that sits or lies (`arrive`) is the way onto the seat and is not counted as crossing.
 */
export function legFacts({ from, to, posture = "stand", arrive = "stand", surfaceBelow }) {
	const facts = [];
	const dx = to.x - from.x, dz = to.z - from.z, length = Math.hypot(dx, dz);
	if (length > TRAVEL && (posture === "sit" || posture === "lie")) facts.push(`moves ${r2(length)} m while ${posture === "sit" ? "sitting" : "lying"} (frames ${from.frame}-${to.frame}); a pin with posture "stand" before it stands it up`);
	if (typeof surfaceBelow !== "function" || length < STEP || posture !== "stand") return facts;
	const crossed = new Map(), skipEnd = arrive === "sit" || arrive === "lie" ? 1 : 0.2;
	for (let d = 0.2; d <= length - skipEnd; d += STEP) {
		const t = d / length, hit = surfaceBelow(from.x + dx * t, from.z + dz * t, 1.6);
		if (!hit?.id || hit.y <= OBSTACLE_TOP) continue;
		const frame = Math.round(from.frame + (to.frame - from.frame) * t);
		const seen = crossed.get(hit.id);
		crossed.set(hit.id, seen ? { ...seen, last: frame } : { first: frame, last: frame, top: hit.y });
	}
	for (const [id, span] of crossed) facts.push(`walks through ${id} (top ${r2(span.top)} m) around frames ${span.first}-${span.last}; route around it with another pin`);
	return facts;
}

/** The fact of a figure standing at (x, z): inside an object whose top is above OBSTACLE_TOP, or none. */
export function standFact(x, z, surfaceBelow) {
	if (typeof surfaceBelow !== "function") return null;
	const hit = surfaceBelow(x, z, 1.6);
	return hit?.id && hit.y > OBSTACLE_TOP ? `stands inside ${hit.id} (top ${r2(hit.y)} m)` : null;
}

/**
 * Every fact of a box person's whole path: each leg (legFacts), each standing pin inside an object (standFact; not a
 * pin right before sitting or lying within 0.6 m, the way onto a seat), from `start` ({ frame 0, x, z }) in
 * `basePosture` (the character's own posture, which holds from frame 0 until a pin names another).
 */
export function pathFacts({ start, pins, basePosture = "stand", surfaceBelow }) {
	const facts = [], ordered = [...pins].sort((a, b) => a.frame - b.frame);
	let posture = basePosture, from = start;
	ordered.forEach((pin, i) => {
		const now = pin.posture ?? posture, next = ordered[i + 1];
		facts.push(...legFacts({ from, to: pin, posture, arrive: now, surfaceBelow }));
		const ontoSeat = next && (next.posture === "sit" || next.posture === "lie") && Math.hypot(next.x - pin.x, next.z - pin.z) <= 0.6;
		if (now === "stand" && !ontoSeat) { const inside = standFact(pin.x, pin.z, surfaceBelow); if (inside) facts.push(`${inside} at frame ${pin.frame}`); }
		posture = now; from = pin;
	});
	return facts;
}

/**
 * The fact of a figure seated on `on` at (x, z), height y, facing `heading` (degrees): its seat's back (a part of the
 * same object at least 0.25 m over the seat, 0.3 m from the hips) in front of it and none behind it, so it faces into
 * the backrest; or none.
 */
export function seatFact({ x, z, y, heading, on, surfaceBelow }) {
	if (typeof surfaceBelow !== "function" || !on || !Number.isFinite(heading)) return null;
	const a = heading * Math.PI / 180, fx = Math.sin(a), fz = Math.cos(a);
	const high = side => { const hit = surfaceBelow(x + fx * 0.3 * side, z + fz * 0.3 * side, y + 1); return hit?.id === on && hit.y > y + 0.25; };
	return high(1) && !high(-1) ? `sits facing into the backrest of ${on}: give the sitting pin heading ${Math.round(((heading + 360) % 360) - 180)} so its back is to the backrest` : null;
}
