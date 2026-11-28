// The rows of a prop with a mass (scene `mass`, engine-simple/load.js), both a difference between what the spec asked
// and what came out (measure.mjs):
//  - load: a prop held past what its holder carries at the distance it is held at: its mass (the holder's share of the
//    hands on it) against what a body of that scale carries at that horizontal distance from its Hips joint (load.js
//    carries), past it on a tenth of a second's worth of frames. One row per prop and holder. Distances come from the
//    clip; the engine does not move a load W's own pose places, nor one past what the default carry brings near.
//  - lift: a lift key of a holding hand with too few frames for the rest its mass asks between the contact and the
//    lift-off (aux.lifts): the frames it wanted and got. One row per prop and key.
import { carries, LIMIT } from "../engine-simple/load.js";
import { seenFrames } from "./prompt.mjs";
import { runsOf, spanTag } from "./instances.mjs";

const r2 = v => Math.round(v * 100) / 100, r1 = v => Math.round(v * 10) / 10;

/** The hands on prop id at frame f, per character: Map id -> hands, and the count in all (aux.holders labels). */
function handsOf(aux, id, f) {
	const h = aux.holders?.[id]?.[f], out = new Map();
	if (!h) return [out, 0];
	if (!h.includes(":")) { out.set(h, aux.grips?.[id]?.[f] ? 1 : 2); return [out, out.get(h)]; } // alone in one hand, or a carry
	const list = h.split("+").map(x => x.replace(/:[LR]$/, ""));
	for (const c of list) out.set(c, (out.get(c) ?? 0) + 1);
	return [out, list.length];
}

/** The load rows of a clip. */
export function loadRows(clip, aux) {
	if (!aux.mass) return [];
	const F = clip.frameCount, seen = seenFrames(clip.fps), out = [];
	for (const p of clip.props) {
		const kg = aux.mass[p.id];
		if (!kg || p.pos.length === 3) continue;
		const cases = new Map();
		for (let f = 0; f < F; f++) {
			const [hands, all] = handsOf(aux, p.id, f);
			for (const [who, n] of hands) {
				const c = clip.characters.find(q => q.id === who);
				if (!c) continue;
				const s = c.scale ?? 1, at = (f * 17) * 3, d = Math.hypot(p.pos[f * 3] - c.pos[at], p.pos[f * 3 + 2] - c.pos[at + 2]), m = kg * n / all, can = carries(s, d);
				if (m <= can) continue;
				const e = cases.get(who) ?? cases.set(who, { who, byF: new Map(), at: new Map(), s }).get(who);
				e.byF.set(f, m - can); e.at.set(f, { m, d, can });
			}
		}
		for (const e of cases.values()) {
			const runs = runsOf(e.byF, seen).filter(r => r.b - r.a + 1 >= seen || r.a === 0 || r.b === F - 1);
			if (!runs.length) continue;
			const note = r => { const x = e.at.get(r.frame), most = LIMIT * e.s ** 4, near = most / x.m; return `${r1(x.m)} kg held ${r2(x.d)} m from ${e.who}'s Hips line (horizontal), f${r.a}-${r.b}; ${e.who} carries ${r1(x.can)} kg there (mass x distance up to ${r2(most)} kg m at its scale, and ${r1(most / (0.25 * e.s))} kg at most)${near >= 0.25 * e.s ? `; it carries this within ${r2(near)} m` : "; it carries this at no distance"}`; };
			const w = runs[0];
			out.push({ key: `load:${p.id}`, label: `${p.id} held past what its holder carries at that distance`, short: "load", value: w.value, unit: "kg", frame: w.frame, who: e.who, prop: p.id, note: note(w), worse: 1, inst: runs.map(r => ({ ...r, tag: spanTag(r), note: note(r) })) });
		}
	}
	return out;
}

/** The lift rows (aux.lifts, load.js liftKey). */
export const liftRows = aux => (aux.lifts ?? []).map(l => ({ key: `lift:${l.prop}`, label: `${l.prop}'s lift: too few frames for the rest its mass asks before it rises`, short: "lift rest", value: l.want - l.got, unit: "frames", frame: l.f, who: l.who, prop: l.prop, note: `${l.who}'s key at f${l.f} (over ${l.over}) starts ${l.want} frames before the ${aux.mass?.[l.prop]} kg ${l.prop} has rested its time in the hand; it waits ${l.got}, so its lift keeps ${Math.max(0, l.over - l.got)} frames`, worse: 1 }));
