// Timing edits on an installed take v3: the take is cut into segments, each playing a SOURCE
// frame range at its own speed (0.1x..4x), and segments can be removed or the take trimmed.
// The edit never touches the compiled take: renderTakeEdit resamples the source arrays (local
// bone quaternions, hips, object tracks) onto the timeline, so undo, reload and a new compile
// all start from the same untouched source. Frame numbers the timeline shows are edited frames;
// keys pinned to them (IK corrections) ride remapFrameKeys when the edit changes.

const SPEED_MIN = 0.1, SPEED_MAX = 4;

/** A saved edit checked against a take of `frames` source frames; null when it is not one. */
export function normalizeTakeEdit(value, frames) {
	if (!Array.isArray(value) || !value.length) return null;
	const ok = value.every(segment => segment && typeof segment.id === "string" && Number.isInteger(segment.sourceStart) && Number.isInteger(segment.sourceEnd)
		&& segment.sourceStart >= 0 && segment.sourceStart <= segment.sourceEnd && (!Number.isFinite(frames) || segment.sourceEnd < frames)
		&& Number.isFinite(segment.speed) && segment.speed >= SPEED_MIN && segment.speed <= SPEED_MAX);
	return ok ? value.map(({ id, sourceStart, sourceEnd, speed }) => ({ id, sourceStart, sourceEnd, speed })) : null;
}
