// A live character and its installed take can both carry the same baked joint
// buffers. The viewport already owns them. Framing and verification read a
// placement and recompile the source (including spec.raw for a recorded track).
export function characterPlacement(character, bodyScale) {
	if (!character || typeof character !== "object") return character;
	const { id, model, x, y, z, rot, scale } = character;
	return { id, model, x, y, z, rot, scale, bodyScale };
}

export function takeInput(take) {
	if (!take || typeof take !== "object") return null;
	const { schema, rig, scale, spec, placement } = take;
	return { schema, rig, scale, spec, placement };
}

// Saving and normalizing a source inspect the spec and whether it has a raw
// track, but copy the two encoded strings verbatim. Keep their slots in order
// without sending the strings in both directions on every document read.
export function mapTakeMetadata(source, transform) {
	const raw = source?.spec?.raw;
	if (typeof raw?.rot !== "string" || typeof raw.hips !== "string") return transform(source);
	const spec = { ...source.spec, raw: { ...raw, rot: null, hips: null } };
	const result = transform({ ...source, spec });
	if (result?.spec?.raw) Object.assign(result.spec.raw, { rot: raw.rot, hips: raw.hips });
	return result;
}
