// What a later compile of the motion writer changed of the props a draft was made from (motion-draft.mjs): the props of
// two clips at frame 0, compared by id, size, shape, place and turn, as the Studio agent is told them in the draft's
// update. A place is told as the base (the middle of the underside), as the draft's standIns and used tell it. Only
// geometry and ids.
//   boxKey(props)                   one text per set of props as a draft holds them: equal texts, the same boxes
//   changesOf(was, now, made, studio) -> [lines]: each prop that is new, moved, turned, resized or no longer in the motion
const r2 = v => Math.round(v * 100) / 100;
const at = p => (Array.isArray(p?.pos) ? p.pos.slice(0, 3).map(r2) : null);
const base = p => { const c = p.pos.slice(0, 3), h = (p.shape === "sphere" ? p.size?.[0] : p.size?.[1]) ?? 0; return [c[0], c[1] - h / 2, c[2]].map(r2); };
const turn = p => (Array.isArray(p?.quat) ? r2(2 * Math.atan2(p.quat[1], p.quat[3]) * 180 / Math.PI) : 0);
const list = v => `[${v.join(", ")}]`;

/** The props of a clip at frame 0 as one text (place to the centimetre, turn to the hundredth of a degree). */
export const boxKey = props => JSON.stringify((props ?? []).map(p => [p.id, p.size, p.shape ?? null, at(p), turn(p)]));

/** The lines of what changed from the props `was` to `now` (clip props); made: { <prop>: { id } }, the draft's
 *  stand-ins; studio(id): whether the prop is an object of the Studio scene the writer read (no stand-in is made for it). */
export function changesOf(was, now, made, studio) {
	const before = new Map((was ?? []).map(p => [p.id, p])), after = new Map((now ?? []).map(p => [p.id, p])), out = [];
	const name = id => (made[id] ? `${id} (${made[id].id})` : id);
	for (const [id, p] of after) {
		const q = before.get(id);
		if (!q) { out.push(`${name(id)}: new in the motion, base ${list(base(p))}${made[id] || studio(id) ? "" : "; the install adds its stand-in"}`); continue; }
		const what = [JSON.stringify(base(q)) === JSON.stringify(base(p)) ? "" : `base ${list(base(q))} -> ${list(base(p))}`, turn(q) === turn(p) ? "" : `turn ${turn(q)} -> ${turn(p)} degrees`, JSON.stringify([q.size, q.shape]) === JSON.stringify([p.size, p.shape]) ? "" : `size ${list(q.size)} -> ${list(p.size)}`].filter(Boolean);
		if (what.length) out.push(`${name(id)}: ${what.join(", ")} in the motion${made[id] ? "; its stand-in stays as it is until the install (the result's propsSet says what that set)" : ""}`);
	}
	for (const id of before.keys()) if (!after.has(id)) out.push(`${name(id)}: no longer in the motion${made[id] ? "; the install removes its stand-in when it is not changed, and keeps it otherwise" : ""}`);
	return out;
}
