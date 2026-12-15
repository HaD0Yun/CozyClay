// Retain embedded pose patches when reading projects created by older editors.
export function normalizeBaked(value) {
	if (!Array.isArray(value) || !value.length) return null;
	const ok = value.every(patch => patch && Array.isArray(patch.bones) && patch.bones.every(name => typeof name === "string") && Array.isArray(patch.frames) && patch.frames.every(Number.isInteger)
		&& Array.isArray(patch.rot) && patch.rot.length === patch.frames.length * patch.bones.length * 4 && patch.rot.every(Number.isFinite)
		&& (patch.hips === undefined || (Array.isArray(patch.hips) && patch.hips.length === patch.frames.length * 3 && patch.hips.every(Number.isFinite))));
	return ok ? value.map(({ bones, frames, rot, hips }) => ({ bones: [...bones], frames: [...frames], rot: [...rot], ...(hips ? { hips: [...hips] } : {}) })) : null;
}

/** The compiled take with its `baked` patches written in: the same take object when there are none. */
