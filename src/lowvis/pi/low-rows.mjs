// The low row: a body that stands on its feet with a hand target the standing body cannot reach (the engine marks those
// frames: aux.assist[who][f][3], engine-simple/low-reach.js), whose centre of mass lies outside its soles on the floor.
// No body stays so: it falls or steps. One row per character: the frames past BALANCE.outside x scale on a tenth of a
// second's worth of frames, each run at its worst. Measured from the clip (the engine's segment table, mass.js, with a
// held prop's mass, the soles of the feet whose lowest corner is within BALANCE.on x scale of the floor); what the
// engine would give the body there with the writer's bow, lean and hip left out is the engine's own record of that frame
// (low-reach.js), said where the pose was the writer's; where the reach assist's own posture is what stays outside, the
// row says that the feet are where they stand (nearer the target, as the writer places them, would carry it). A span
// the at-rest balance row tells (balance.mjs) is that row's alone (besideRest).
import { INDEX as J, JOINT_COUNT } from "../rig17.js";
import { centreOf, cornersOf, moveInside } from "../engine-simple/mass.js";
import { qRotate } from "../engine-simple/math.js";
import { BALANCE, withHeld } from "./balance.mjs";
import { seenFrames } from "./prompt.mjs";
import { runsOf, spanTag } from "./instances.mjs";

const MM = 1000, mm = v => Math.round(v * MM), deg = v => Math.round(v);

/** The low rows of a clip. */
export function lowRows(clip, aux) {
	const F = clip.frameCount, seen = seenFrames(clip.fps), out = [];
	for (const c of clip.characters) {
		const list = aux.assist?.[c.id] ?? [], s = c.scale ?? 1, byF = new Map(), at = new Map();
		for (let f = 0; f < Math.min(F, list.length); f++) {
			if (!list[f]?.[3]) continue;
			const P = { pos: [], quat: [] };
			for (let j = 0; j < JOINT_COUNT; j++) { const i = f * JOINT_COUNT + j; P.pos.push([c.pos[i * 3], c.pos[i * 3 + 1], c.pos[i * 3 + 2]]); P.quat.push([c.quat[i * 4], c.quat[i * 4 + 1], c.quat[i * 4 + 2], c.quat[i * 4 + 3]]); }
			const pts = [0, 1].flatMap(i => { const cs = cornersOf(P, i, s), low = Math.min(...cs.map(p => p[1])); return low <= BALANCE.on * s ? cs.filter(p => p[1] <= low + 0.02 * s).map(p => [p[0], p[2]]) : []; });
			if (!pts.length) continue;
			const m = withHeld(centreOf(P, s), c.id, f, clip, aux, s), d = moveInside([m[0], m[2]], pts, 0), o = Math.hypot(...d);
			if (o <= BALANCE.outside * s) continue;
			byF.set(f, o * MM); at.set(f, { P, d });
		}
		const runs = runsOf(byF).filter(r => r.b - r.a + 1 >= seen);
		if (!runs.length) continue;
		const note = r => {
			const { P, d } = at.get(r.frame), z = qRotate(P.quat[J.Hips], [0, 0, 1]), x = qRotate(P.quat[J.Hips], [1, 0, 0]), fw = -(d[0] * z[0] + d[1] * z[2]), lf = -(d[0] * x[0] + d[1] * x[2]);
			const side = Math.abs(fw) >= Math.abs(lf) ? (fw > 0 ? "front" : "back") : lf > 0 ? "left" : "right", n = [...byF.keys()].filter(f => f >= r.a && f <= r.b).length;
			const e = list[r.frame], own = e[3].open, assisted = e[0] > 0 || e[1] > 0, number = v => (v == null ? "?" : mm(v));
			const moved = v => `${Math.abs(mm(v))} mm ${v < 0 ? "forward" : "back"}`, better = own && own.out != null && own.out * MM < r.value - BALANCE.outside * s * MM; // the engine's own posture is said where it is nearer its feet by more than the row's own limit
			const then = better ? `; with no bow, lean or hip key the engine gives the body there: trunk ${deg(own.trunk)} deg from upright, knees ${deg(own.knee)} deg, hips ${mm(own.drop)} mm down and ${moved(own.back)}, centre of mass ${number(own.out)} mm outside`
				: !own && assisted ? `; the reach assist lowers it and puts its hips ${moved(e[2])}, and that keeps it outside with the feet where they stand (feet nearer the target carry it)` : "";
			return `toward its ${side}, at a hand target the standing body cannot reach; over ${Math.round(BALANCE.outside * s * MM)} mm on ${n} frame${n === 1 ? "" : "s"}, ${spanTag(r)}${then}`;
		};
		const w = runs[0];
		out.push({ key: `low:${c.id}`, label: "centre of mass outside its soles", short: "low balance", value: w.value, unit: "mm", frame: w.frame, who: c.id, worse: 1, spike: BALANCE.outside * s * MM, note: note(w), inst: runs.map(r => ({ ...r, tag: spanTag(r), note: note(r) })) });
	}
	return out;
}

/** Rows (the measured ones and the at-rest balance rows, balance.mjs) with the low rows' spans left out where the
 *  balance row of that body tells the same frames: one row tells one span. */
export function besideRest(rows) {
	const rest = new Map(rows.filter(r => r.key.startsWith("balance:")).map(r => [r.who, r.inst ?? []]));
	return rows.flatMap(r => {
		if (!r.key.startsWith("low:") || !rest.has(r.who)) return [r];
		const inst = r.inst.filter(x => !rest.get(r.who).some(y => y.a <= x.b && x.a <= y.b));
		return inst.length ? [{ ...r, value: inst[0].value, frame: inst[0].frame, note: inst[0].note, inst }] : [];
	});
}
