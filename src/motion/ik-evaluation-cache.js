// Index IK rows by track once per state. Document edits rebuild the keys Map.
const caches = new WeakMap();
export function evaluationEntries(ikState) {
	const keys = ikState.keys, cached = caches.get(ikState);
	if (cached?.keys === keys && cached.size === keys.size) return cached.tracks;
	const tracks = new Map();
	for (const [frame, row] of keys) for (const [id, key] of row) (tracks.get(id) ?? tracks.set(id, []).get(id)).push([frame, key]);
	for (const entries of tracks.values()) entries.sort(([a], [b]) => a - b);
	caches.set(ikState, { keys, size: keys.size, tracks });
	return tracks;
}
export function entriesForTrack(keys, trackId) {
	return [...keys].flatMap(([at, row]) => row.has(trackId) ? [[at, row.get(trackId)]] : []).sort(([a], [b]) => a - b);
}
export const invalidateEvaluationEntries = ikState => caches.delete(ikState);
