// Effective visibility of a scene record through its parents and its carrying
// character. Pure and dependency-free, so the renderers, the agent commands and
// the effects can share it; scene-objects.js re-exports it.

/** True when this record, a parent above it, or a character carrying any of
 *  those records is hidden. A cycle in parent links ends the walk. When the
 *  id is in `objects`, that stored record is what the walk reads, so a display
 *  copy cannot disagree with the authored flag. Nothing in the lists is changed. */
export function isEffectivelyHidden(entity, objects = [], characters = []) {
	if (!entity || typeof entity !== "object") return false;
	const byId = new Map();
	for (const object of objects) {
		if (object && typeof object.id === "string") byId.set(object.id, object);
	}
	const hiddenCharacters = new Set();
	for (const character of characters) {
		if (character && typeof character.id === "string" && character.hidden === true) hiddenCharacters.add(character.id);
	}
	const visited = new Set();
	let record = byId.get(entity.id) ?? entity;
	while (record) {
		if (record.hidden === true || hiddenCharacters.has(record.attach?.characterId)) return true;
		visited.add(record.id);
		const { parent } = record;
		record = typeof parent === "string" && !visited.has(parent) ? byId.get(parent) : null;
	}
	return false;
}
