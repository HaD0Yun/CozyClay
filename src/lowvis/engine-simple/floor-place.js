// A place on the floor given as a place on a prop: the `to` of walk, run, push and launch takes the place form a hand
// target takes, {on: propId, at?: [x, y, z]} (at from the prop's centre along the axes of its size, turned with it;
// none: its centre; a place on a part is written so by resolveParts first, parts.js), and the body goes to the floor
// point under that place, where the scene puts the prop (as the places of a body action `on` a prop are written). So a
// prop moved in the scene moves every floor target that names it. resolveFloor writes each such `to` as the [x, z] the
// engine reads, before anything else reads the spec; a spec without one is returned as it is (the same object).
// Pure JS: node, the browser and the sidecar.
const FLOOR = new Set(["walk", "run", "push", "launch"]);
const vec = (v, n) => Array.isArray(v) && v.length === n && v.every(Number.isFinite);
const placed = o => o && typeof o === "object" && o.to && typeof o.to === "object" && !Array.isArray(o.to);

/** The spec with every floor target on a prop written as world [x, z]. def: the scene (its props: at, turn, size).
 *  Throws a refusal that names the action for a prop the scene does not have or an at that is not [x, y, z]. */
export function resolveFloor(spec, def) {
	if (!Object.values(spec ?? {}).some(acts => Array.isArray(acts) && acts.some(a => Array.isArray(a) && FLOOR.has(a[1]) && placed(a[2])))) return spec;
	const props = new Map((def?.props ?? []).map(p => [p.id, p])), lines = new Set((def?.lines ?? []).map(l => l.id)), out = {};
	for (const [id, acts] of Object.entries(spec)) {
		out[id] = !Array.isArray(acts) ? acts : acts.map(a => {
			if (!Array.isArray(a) || !FLOOR.has(a[1]) || !placed(a[2])) return a;
			const [f, verb, o] = a, where = `${id} ${verb} at frame ${f}`, p = props.get(o.to.on);
			if (typeof o.to.on !== "string") throw new Error(`engine-simple: ${where}: to wants [x, z] or {on: propId, part?, at?}, got ${JSON.stringify(o.to)}`);
			if (!p) throw new Error(`engine-simple: ${where}: to names ${o.to.on}, ${lines.has(o.to.on) ? "a line, which has no place of its own on the floor" : "which is no prop of the scene"} (props: ${[...props.keys()].join(", ") || "none"})`);
			if (o.to.at !== undefined && !vec(o.to.at, 3)) throw new Error(`engine-simple: ${where}: to.at wants [x, y, z] from ${p.id}'s centre, got ${JSON.stringify(o.to.at)}`);
			const [x, , z] = o.to.at ?? [0, 0, 0], t = (p.turn ?? 0) * Math.PI / 180, cs = Math.cos(t), sn = Math.sin(t); // its own frame: the scene's turn about Y (prop-frame.js toWorld)
			return [f, verb, { ...o, to: [p.at[0] + x * cs + z * sn, p.at[2] + z * cs - x * sn] }];
		});
	}
	return out;
}
