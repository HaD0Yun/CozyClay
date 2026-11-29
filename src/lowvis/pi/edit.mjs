// The edit argument of the motion tool: a change to the kept spec stated by its actions, so a change costs the
// writer the actions it changes, not the whole spec again; and a change to the kept scene stated by its ids.
//   applyEdit(spec, { <id>: [[frame, verb, options | null], ...] | { <field>: value } | null, frames?: n }, scene)
//     -> { spec, scene, did, said } | { error }
// An action is named by its id, frame and verb. When an id has more than one action with the same frame and verb
// (two pose layers on one frame), the edit's first entry with that frame and verb names the first of them, its second
// the second, and so on, in list order. A named action is replaced in place; an entry that names none is added at the
// end of the id's list; options null removes the named action. Every action the edit does not name stays byte-equal and
// in its place. An id the edit leaves with no action is taken out of the spec (the engine reads an id with an empty list
// as it reads an id that is not there), so a character or prop taken out of the scene can be taken out by an edit.
// The scene, by id: an object sets those fields of that character or prop of the kept scene (a field null takes it
// out; an id the scene lacks is added: a character when it has a heading, else a prop); null takes the character or
// prop out of the scene and its actions out of the spec; frames: n sets the scene's frames. Every entry the edit does
// not name stays byte-equal and in its place. An id's actions and its scene entry go in separate calls.
// An entry that does not read as one of these, or a removal that names no action or no id, refuses the whole edit:
// nothing of it is applied, and the message names the entry.
const isObject = v => v !== null && typeof v === "object" && !Array.isArray(v);
// the fields a scene entry has (compile-tool.mjs problems; a Studio's kind, scene.js); id names the entry
const FIELDS = new Set(["id", "at", "heading", "scale", "tint", "size", "turn", "moves", "mass", "shape", "hollow", "line", "parts", "kind"]);

/** The scene with one entry's fields set (null: the entry taken out). -> { scene, said } | { error }. */
function sceneEntry(scene, id, fields) {
	const kinds = ["characters", "props"], kind = kinds.find(k => (scene[k] ?? []).some(e => e?.id === id)), out = { ...scene };
	if (fields === null) {
		if (!kind) return { error: `edit.${id}: null takes an id out of the scene, and the scene has no ${id}` };
		out[kind] = scene[kind].filter(e => e?.id !== id);
		return { scene: out, said: `${id} taken out` };
	}
	const set = (e = { id }) => { const next = { ...e }; for (const [k, v] of Object.entries(fields)) if (k !== "id") { if (v === null) delete next[k]; else next[k] = v; } return next; };
	if (kind) { out[kind] = scene[kind].map(e => (e?.id === id ? set(e) : e)); return { scene: out, said: `${id} ${Object.keys(fields).filter(k => k !== "id").join(", ") || "unchanged"}` }; }
	const into = fields.heading !== undefined ? "characters" : "props";
	out[into] = [...(scene[into] ?? []), set()];
	return { scene: out, said: `${id} added` };
}

export function applyEdit(spec, edit, scene = null) {
	if (!isObject(edit)) return { error: `edit: want { <id>: [[frame, verb, options], ...] }, got ${JSON.stringify(edit)}` };
	const acting = Object.values(edit).some(Array.isArray), scenic = Object.entries(edit).filter(([, v]) => !Array.isArray(v));
	// no spec sent yet (null): actions start one where a scene is placed; a spec that was sent and does not read as one is no spec to edit
	if (!isObject(spec) && (spec != null || (acting && !isObject(scene)) || (!acting && !scenic.length))) return { error: "edit: there is no spec yet. Send spec first" };
	if (scenic.length && !isObject(scene)) return { error: "edit: there is no scene yet. Send scene first" };
	let out = structuredClone(isObject(spec) ? spec : {}), place = scene;
	const did = { replaced: 0, added: 0, removed: 0 }, changed = [];
	for (const [id, value] of scenic) {
		if (id === "frames" && typeof value === "number") { place = { ...place, frames: value }; changed.push(`frames ${value}`); continue; }
		if (value !== null && !isObject(value)) return { error: `edit.${id}: want a list of [frame, verb, options], an object of scene fields, or null, got ${JSON.stringify(value)}` };
		const odd = Object.keys(value ?? {}).filter(k => !FIELDS.has(k));
		if (odd.length) return { error: `edit.${id}: ${odd.join(", ")} ${odd.length === 1 ? "is no field" : "are no fields"} of a scene entry (fields: ${[...FIELDS].join(", ")})` };
		const r = sceneEntry(place, id, value);
		if (r.error) return r;
		place = r.scene; changed.push(r.said);
		if (value === null && out[id]) { did.removed += Array.isArray(out[id]) ? out[id].length : 0; delete out[id]; }
	}
	for (const [id, entries] of Object.entries(edit)) {
		if (!Array.isArray(entries)) continue;
		const list = Array.isArray(out[id]) ? out[id] : [], named = list.slice(), taken = new Map(), gone = new Set();
		for (const e of entries) {
			if (!Array.isArray(e) || e.length < 2 || e.length > 3 || !Number.isInteger(e[0]) || typeof e[1] !== "string" || (e.length === 3 && e[2] !== null && !isObject(e[2]))) return { error: `edit.${id}: want [frame, verb, options] (options an object, or null to remove), got ${JSON.stringify(e)}` };
			const key = `${e[0]}\u0000${e[1]}`, nth = taken.get(key) ?? 0;
			taken.set(key, nth + 1);
			const such = named.filter(a => Array.isArray(a) && a[0] === e[0] && a[1] === e[1]), target = such[nth]; // the nth action of the spec as it was before this edit
			if (e[2] === null) {
				if (!target) return { error: `edit.${id}: ${JSON.stringify(e)} removes an action that is not there: ${id} has ${such.length ? `only ${such.length}` : "no"} action${such.length === 1 ? "" : "s"} at frame ${e[0]} with verb "${e[1]}"` };
				gone.add(target); did.removed++;
			} else if (!target) { list.push(e); did.added++; }
			else { list[list.indexOf(target)] = e; did.replaced++; }
		}
		const left = gone.size ? list.filter(a => !gone.has(a)) : list;
		if (left.length) out[id] = left; else delete out[id];
	}
	if (!acting && !isObject(spec)) out = spec; // a scene change alone leaves a missing spec missing
	const count = Object.values(out ?? {}).reduce((n, acts) => n + (Array.isArray(acts) ? acts.length : 0), 0);
	const actions = acting || did.removed || !changed.length ? `${did.replaced} replaced, ${did.added} added, ${did.removed} removed; ` : "";
	return { spec: out, scene: place, did: changed.length ? { ...did, scene: changed.length } : did, said: `edit: ${actions}${changed.length ? `scene: ${changed.join("; ")}; ` : ""}${isObject(out) ? `the spec now has ${count} actions` : "no spec yet"}` };
}
