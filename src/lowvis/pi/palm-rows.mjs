// The palm rows (measure.mjs): a hand whose target lies on a surface puts its palm there (or the point its `with`
// names) and turns to lay that face on the surface, within the wrist's range (engine-simple/touch.js). Where
// the range stops it, the face lies off the surface: one row per character and hand, the angle left past OFF degrees on
// a tenth of a second's worth of frames after the key's blend, with each run of frames as an instance (instances.mjs).
// Values come from the engine's aux.touch alone (what the clip's hand turn leaves, measured in the solve).
import { seenFrames } from "./prompt.mjs";
import { runsOf, spanTag } from "./instances.mjs";

const SIDE = ["L", "R"];
/** Degrees: a face left further than this off the surface it meets is told. */
const OFF = 20;

/** The palm rows of a clip. */
export function palmRows(clip, aux) {
	const seen = seenFrames(clip.fps), out = [];
	for (const [who, list] of Object.entries(aux.touch ?? {})) [0, 1].forEach(i => {
		const byF = new Map(), at = new Map();
		list.forEach((row, f) => { const e = row?.[i]; if (e?.off > OFF) { byF.set(f, e.off); at.set(f, e); } });
		const runs = runsOf(byF).filter(r => r.b - r.a + 1 >= seen);
		if (!runs.length) return;
		const note = r => { const e = at.get(r.frame), n = [...byF.keys()].filter(f => f >= r.a && f <= r.b).length; return `${SIDE[i]} hand on ${e.on ?? "a point"}, the action at f${e.key}: its ${e.with} turned toward the surface within the wrist's range (toward the palm 80 deg, the back 70, the thumb 20, the little finger 30, the forearm's twist 85) and left off it; at the worst frame twist ${Math.round(e.twist)}, bend ${Math.abs(Math.round(e.flex))} toward the ${e.flex >= 0 ? "palm" : "back"}, ${Math.abs(Math.round(e.ulnar))} toward the ${e.ulnar >= 0 ? "little finger" : "thumb"}; over ${OFF} deg on ${n} frame${n === 1 ? "" : "s"}, f${r.a}-${r.b}`; };
		const w = runs[0];
		out.push({ key: `palm:${who}:${i}`, label: `${SIDE[i]} hand's face off the surface it meets`, short: "palm off", value: w.value, unit: "deg", frame: w.frame, who, note: note(w), worse: 1, inst: runs.map(r => ({ ...r, tag: spanTag(r), note: note(r) })) });
	});
	return out;
}
