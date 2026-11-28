// The scene a follow-up motion's tool holds: the writer's last scene (kept with the take that plays, motion-kept.mjs)
// as the Studio has it now, and what changed since, told as a difference (motion-run.mjs). A prop the Studio moved,
// resized or turned has the Studio's place, size or turn; one the Studio no longer has is gone (unless the take moves it
// or a bone carries it: the Studio tells those apart); an object the Studio lists that the last motion was neither given
// nor used is new (only for a take that keeps what it was given: an older take tells nothing new); a character the
// Studio no longer lists leaves, and one whose scale or tint changed has the Studio's.
const near = (a, b, by) => Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((v, k) => Math.abs(v - b[k]) <= by);
const NEAR = 0.006; // m, as motion-run.mjs beforeOf compares
const json = v => JSON.stringify(v);

/** What a count left out of the writer's scene (scene.js ids.left: [{ id, studio }]), said to the motion's caller with its
 *  start and with its result: { notGiven: text }, or {} when nothing was left out. */
export const notGivenOf = left => (left?.length ? { notGiven: `${left.length} of the scene's objects went to the motion writer by id only, not whole (the start's held lists the ones it has); a request that names one, by its id or name, gives it whole.` } : {});
/** The props the writer made under the id of an object it was not given (placed: install.js placed), as a sentence after
 *  notGiven, or "": each is a new object beside the Studio's own, which stands as it was. */
export function madeBeside(left, placed) {
	const twice = (left ?? []).filter(o => placed?.[o.id] && placed[o.id] !== o.studio);
	return twice.length ? ` The motion writer made its own ${twice.map(o => `${o.id} (${placed[o.id]})`).join(", ")}: new, beside ${twice.map(o => o.studio).join(", ")} of the Studio, which it was not given.` : "";
}

/** { held, since } of entry (keptMotion's answer) against studio (scene.js studioScene's answer): held is the scene the
 *  tool starts from, entry.scene itself when nothing changed; since: one text per kind of change, in the order moved,
 *  resized, turned, new, gone, characters gone, bodies. */
export function heldOf(entry, studio) {
	const now = new Map(studio.scene.props.map(p => [p.id, p])), cast = new Map(studio.scene.characters.map(c => [c.id, c])), onBone = new Set((studio.scene.attached ?? []).map(a => a.id));
	const moved = [], resized = [], turned = [], gone = [], left = [], bodies = [], characters = [], props = [];
	for (const c of entry.scene.characters) {
		const n = cast.get(c.id);
		if (!n) { left.push(c.id); continue; }
		const scale = Math.abs((c.scale ?? 1) - (n.scale ?? 1)) > 1e-6, tint = String(c.tint ?? "").toLowerCase() !== String(n.tint ?? "").toLowerCase();
		if (!scale && !tint) { characters.push(c); continue; }
		const { scale: _s, tint: _t, ...rest } = c;
		characters.push({ ...rest, ...(n.scale !== undefined && n.scale !== 1 ? { scale: n.scale } : {}), ...(n.tint ? { tint: n.tint } : {}) });
		bodies.push(`${c.id}${scale ? ` scale ${c.scale ?? 1} -> ${n.scale ?? 1}` : ""}${tint ? ` tint ${c.tint ?? "none"} -> ${n.tint ?? "none"}` : ""}`);
	}
	for (const p of entry.scene.props ?? []) {
		const n = now.get(p.id);
		if (p.line || (!n && (p.moves || onBone.has(p.id)))) { props.push(p); continue; }
		if (!n) { gone.push(p.id); continue; }
		let q = p;
		if (!near(p.size, n.size, NEAR)) { q = { ...q, size: n.size }; resized.push(`${p.id} ${json(p.size)} -> ${json(n.size)}`); }
		if (Math.abs((p.turn ?? 0) - (n.turn ?? 0)) > 0.5) { const { turn: _t, ...rest } = q; q = { ...rest, ...(n.turn ? { turn: n.turn } : {}) }; turned.push(`${p.id} ${p.turn ?? 0} -> ${n.turn ?? 0}`); }
		if (!p.moves && !near(p.at, n.at, NEAR)) { q = { ...q, at: n.at }; moved.push(`${p.id} ${json(p.at)} -> ${json(n.at)}`); }
		props.push(q);
	}
	// given: { <Studio id>: the id the writer was given it under } (motion-run.mjs): an object given under another id since
	// is another object (the Studio gives a removed object's id to the next one of its kind)
	// (a tie that holds gives the object its prop's id, which the last scene has: scene.js)
	const had = new Set((entry.scene.props ?? []).map(p => p.id)), given = entry.given && typeof entry.given === "object" && !Array.isArray(entry.given) ? entry.given : null;
	const fresh = given ? studio.scene.props.filter(p => !p.line && !had.has(p.id) && given[studio.ids.props[p.id]?.id] !== p.id) : [];
	props.push(...fresh);
	const since = [moved.length && `moved ${moved.join(", ")}`, resized.length && `resized ${resized.join(", ")}`, turned.length && `turned ${turned.join(", ")}`, fresh.length && `new ${fresh.map(p => p.id).join(", ")}`,
		gone.length && `gone ${gone.join(", ")}`, left.length && `characters gone ${left.join(", ")}`, bodies.length && `bodies ${bodies.join(", ")}`].filter(Boolean);
	return { held: since.length ? { ...entry.scene, characters, props } : entry.scene, since };
}
