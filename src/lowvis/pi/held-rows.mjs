// The rows of a place, and two things the engine does to a body or a held prop that no spec word asked for (measure.mjs):
//  - place: how far the prop is from its target on the frame the place ends; who placed it, whether they held it, who
//    holds it on. A held place sends each holding hand where the prop lands on its target (engine-simple/place.js): a
//    let-go within the 10 mm a hand counts as on its target (the reach rows) is on it (tol, told.mjs); past it, the note
//    names each holding hand that ended off the point the place sent it to, and how far that lies past its reach.
//  - heldTurn: a prop in one hand alone is fixed in that hand as it lay when the hand came to hold it alone (take.js,
//    share.js), and the hand is turned with the forearm (solve.js), so moving the arm tips the prop. One row per
//    character and prop: how far the prop's up axis has tipped from how it lay at the take (a turn about the vertical
//    is not counted: the body's heading and a swing about it turn it so), past TURN on a tenth of a second's worth of
//    frames. An aim (pose aim) asks for the turn: on its frames nothing is counted and the prop's pose there is the one
//    measured from afterwards.
//  - assist: the reach assist (solve.js) hinges the hips and lowers them toward a hand target past 0.95 of the arm's
//    reach. One row per character: the hinge it added, past HINGE on a tenth of a second's worth of frames.
// Each row lists its runs of frames as instances (instances.mjs). Values come from the clip and aux alone.
import { qConj, qMul, qRotate } from "../engine-simple/math.js";
import { seenFrames } from "./prompt.mjs";
import { runsOf, spanTag } from "./instances.mjs";

const DEG = 180 / Math.PI, MM = 1000, SIDE = ["L", "R"], PLACE_TOL = 0.01;
/** Degrees: a one-hand prop tipped further than this from how it lay at the take is told. */
const TURN = 30;
/** Degrees: a reach assist hinge further than this is told. */
const HINGE = 45;

/** The hand of a one-hand hold on frame f of prop id: { who, i } or null (aux.holders: "<id>" with aux.grips naming the
 *  hand, or one "<id>:<side>" of a shared hold). */
const oneHand = (aux, id, f) => {
	const h = aux.holders?.[id]?.[f];
	if (!h || h.includes("+")) return null;
	const g = aux.grips?.[id]?.[f];
	if (g && g.c === h) return { who: h, i: g.hand };
	const m = /^(.*):([LR])$/.exec(h);
	return m ? { who: m[1], i: m[2] === "L" ? 0 : 1 } : null;
};

/** The heldTurn rows of a clip. */
export function heldTurnRows(clip, aux) {
	const F = clip.frameCount, seen = seenFrames(clip.fps), out = [];
	for (const p of clip.props) {
		if (p.quat.length === 4) continue;
		const q = f => Array.from(p.quat.slice(f * 4, f * 4 + 4)), cases = new Map();
		let run = null;
		for (let f = 0; f < F; f++) {
			const h = oneHand(aux, p.id, f), key = h && `${h.who}|${h.i}`;
			if (!h) { run = null; continue; }
			if (!run || run.key !== key) run = { key, from: f, q0: q(f) };
			if ((aux.aimed?.[h.who]?.[f]?.[h.i] ?? 0) > 0) { run.q0 = q(f); continue; } // an aim turns it: asked
			const up = qRotate(qMul(q(f), qConj(run.q0)), [0, 1, 0]), tip = Math.acos(Math.max(-1, Math.min(1, up[1]))) * DEG;
			if (tip <= TURN) continue;
			const e = cases.get(h.who) ?? cases.set(h.who, { who: h.who, byF: new Map(), takes: new Map() }).get(h.who);
			e.byF.set(f, tip); e.takes.set(f, { i: h.i, from: run.from });
		}
		for (const e of cases.values()) {
			const runs = runsOf(e.byF, seen).filter(r => r.b - r.a + 1 >= seen || r.a === 0 || r.b === F - 1);
			if (!runs.length) continue;
			const note = r => { const t = e.takes.get(r.frame), n = [...e.byF.keys()].filter(f => f >= r.a && f <= r.b).length; return `in ${e.who}'s ${SIDE[t.i]} hand alone since f${t.from}, fixed in it as it lay then, and the hand turns with the forearm; tipped over ${TURN} deg on ${n} frame${n === 1 ? "" : "s"}, f${r.a}-${r.b} (a turn about the vertical not counted)`; };
			const w = runs[0];
			out.push({ key: `heldTurn:${e.who}`, label: `${p.id} in one hand tipped from how it lay at the take`, short: "held tip", value: w.value, unit: "deg", frame: w.frame, who: e.who, prop: p.id, note: note(w), worse: 1, inst: runs.map(r => ({ ...r, tag: spanTag(r), note: note(r) })) });
		}
	}
	return out;
}

/** The assist rows of a clip. */
export function assistRows(clip, aux) {
	const F = clip.frameCount, seen = seenFrames(clip.fps), out = [];
	for (const c of clip.characters) {
		const list = aux.assist?.[c.id] ?? [], byF = new Map();
		for (let f = 0; f < Math.min(F, list.length); f++) if (list[f][0] * DEG > HINGE) byF.set(f, list[f][0] * DEG);
		const runs = runsOf(byF, seen).filter(r => r.b - r.a + 1 >= seen);
		if (!runs.length) continue;
		const note = r => { let drop = 0; for (let f = r.a; f <= r.b; f++) drop = Math.max(drop, list[f][1]); const n = [...byF.keys()].filter(f => f >= r.a && f <= r.b).length; return `toward a hand target past 0.95 of the arm's reach; hips lowered up to ${Math.round(drop * 1000)} mm; over ${HINGE} deg on ${n} frame${n === 1 ? "" : "s"}, f${r.a}-${r.b}`; };
		const w = runs[0];
		out.push({ key: `assist:${c.id}`, label: "hips hinged by the reach assist", short: "assist hinge", value: w.value, unit: "deg", frame: w.frame, who: c.id, note: note(w), worse: 1, inst: runs.map(r => ({ ...r, tag: spanTag(r), note: note(r) })) });
	}
	return out;
}

/** The place rows (aux.placed, engine-simple/share.js placed): one per prop and frame its hands let go on. */
export function placeRows(aux) {
	const hands = p => (p.hands ?? []).filter(h => h.d > PLACE_TOL).map(h => `${h.who}'s ${SIDE[h.i]} hand ended ${Math.round(h.d * MM)} mm off where the place sends it${h.beyond > 0.005 ? `, which is ${Math.round(h.beyond * MM)} mm beyond the arm's reach from the shoulder` : ""}`).join("; ");
	return aux.placed.map(p => {
		const on = aux.holders?.[p.prop]?.[p.f], who = p.who?.join(" and "), note = [p.held === false && `${who} did not hold ${p.prop}, so the place did not move it`, p.miss > PLACE_TOL && hands(p), on && `${on} hold it on`].filter(Boolean).join("; ");
		return { key: `place:${p.prop}`, label: p.held === false ? `place: ${p.prop} is this far from its target` : `place: ${p.prop} let go this far from its target`, short: "place miss", value: p.miss * MM, unit: "mm", frame: p.f, prop: p.prop, ...(note ? { note } : { normal: 0 }), ...(p.held && !on ? { tol: PLACE_TOL * MM } : {}), worse: 1, spike: 30 }; // normal 0: on its target, let go by hands that held it
	});
}
