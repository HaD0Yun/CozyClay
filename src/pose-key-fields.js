/** The keys a user set on the jointed bodies of a stored object: { poseKeys: { place: [{ frame, tracks }] } }, or nothing. */
export function poseKeyFields(record) {
	const kept = Object.entries(record?.poseKeys ?? {}).filter(([, rows]) => Array.isArray(rows) && rows.length
		&& rows.every(row => Number.isInteger(row?.frame) && row.frame >= 0 && row.tracks && typeof row.tracks === "object"));
	return kept.length ? { poseKeys: Object.fromEntries(kept) } : {};
}
