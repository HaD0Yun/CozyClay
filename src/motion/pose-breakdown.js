/** Nearest authored keys on opposite sides of the playhead. */
export function breakdownNeighbors(keyedFrames, frame) {
	const before = Math.max(...keyedFrames.filter(value => value < frame));
	const after = Math.min(...keyedFrames.filter(value => value > frame));
	if (!Number.isFinite(before) || !Number.isFinite(after)) return null;
	return { before, after, weight: (frame - before) / (after - before) };
}
