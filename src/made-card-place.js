// A made card's records put into a scene, after buildKit (kits/index.js): fresh records with ids and names unique
// against the scene's objects, the root at the given place, every other record keeping its pose relative to the
// root and hanging off the copy of its own parent. The card itself is never changed: each place is a new copy.
//   placeMadeCard(card, existing, { position?, name? }) -> { records, rootId } | { error }
import { normalizeSceneObject } from "./kernel/doc-store.js";
import { freshObjectId, nameHolder } from "./object-made.js";
import { fromRootFrame } from "./kernel/page-camera.js";

/** `base`, `base 2`, ... the first that no row's name (or handle, object-made.js) already holds. */
function freeName(base, rows) {
	let name = base;
	for (let n = 2; nameHolder(rows, name); n += 1) name = `${base} ${n}`;
	return name;
}

/**
 * The records of `card` (the root first) at `position` ({ x, z, rot }: the root's floor point, world m, and yaw
 * degrees; y, when given, is the root's height, otherwise the card's), named and identified uniquely against
 * `existing`. `name` renames the root. All or nothing: a record this build cannot hold, or one that would stand
 * outside the scene's position limits there, refuses the whole card.
 */
export function placeMadeCard(card, existing = [], { position = {}, name } = {}) {
	const records = card?.records;
	if (!Array.isArray(records) || !records.length) return { error: "the card holds no records" };
	const scene = Array.isArray(existing) ? existing.filter(Boolean) : [], out = [], ids = new Map();
	for (const [index, record] of fromRootFrame(records, position).entries()) {
		const rows = [...scene, ...out];
		const base = index === 0 && typeof name === "string" && name.trim() ? name.trim() : String(record.name || record.renderer);
		const parent = index === 0 ? null : ids.get(record.parent);
		if (index > 0 && !parent) return { error: `record ${index + 1} hangs off ${record.parent}, which is not before it in the card` };
		const placed = normalizeSceneObject({ ...record, id: freshObjectId(String(record.renderer), rows), name: freeName(base, rows), parent });
		if (!placed) return { error: `record ${index + 1} (${record.renderer}) cannot be placed in this build` };
		// a record the scene would pull back inside its limits would no longer stand where the card has it against the root
		if (["x", "y", "z"].some(axis => Math.abs(placed[axis] - record[axis]) > 1e-6)) return { error: `record ${index + 1} would stand outside the scene's limits there` };
		ids.set(record.id, placed.id);
		out.push(placed);
	}
	return { records: out, rootId: out[0].id };
}
