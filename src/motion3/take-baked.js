// Retain embedded pose patches when reading projects created by older editors.
export function normalizeBaked(value) {
	if (!Array.isArray(value) || !value.length) return null;
	const ok = value.every(patch => patch && Array.isArray(patch.bones) && patch.bones.every(name => typeof name === "string") && Array.isArray(patch.frames) && patch.frames.every(Number.isInteger)
		&& Array.isArray(patch.rot) && patch.rot.length === patch.frames.length * patch.bones.length * 4 && patch.rot.every(Number.isFinite)
		&& (patch.hips === undefined || (Array.isArray(patch.hips) && patch.hips.length === patch.frames.length * 3 && patch.hips.every(Number.isFinite))));
	return ok ? value.map(({ bones, frames, rot, hips }) => ({ bones: [...bones], frames: [...frames], rot: [...rot], ...(hips ? { hips: [...hips] } : {}) })) : null;
}

/** The compiled take with its `baked` patches written in: the same take object when there are none. */
export function applyBaked(take) {
	const baked = take && normalizeBaked(take.baked);
	if (!baked || !take.rot) return take;
	const B = take.bones.length, rot = new Float32Array(take.rot), hips = new Float32Array(take.hips);
	for (const patch of baked) {
		const index = patch.bones.map(name => take.bones.indexOf(name));
		patch.frames.forEach((frame, i) => {
			if (frame < 0 || frame >= take.frameCount) return;
			index.forEach((b, j) => { if (b >= 0) for (let k = 0; k < 4; k++) rot[(frame * B + b) * 4 + k] = patch.rot[(i * patch.bones.length + j) * 4 + k]; });
			if (patch.hips) for (let k = 0; k < 3; k++) hips[frame * 3 + k] = patch.hips[i * 3 + k];
		});
	}
	return { ...take, rot, hips };
}
