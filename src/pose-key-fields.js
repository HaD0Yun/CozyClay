const isTurn = value => Array.isArray(value) && value.every(Number.isFinite);
const isSpan = span => Number.isInteger(span?.start) && span.start >= 0 && [span.q, span.p ?? span.q].every(list => Array.isArray(list) && list.length === span.q.length && list.every(isTurn));

/** What a user changed on the jointed bodies of a stored object, by the place of the body in it: `poseKeys`, the keys
 * ([{ frame, tracks }]), and `poseMotion`, the keys merged into its movement, as the change of each joint on every frame
 * from `start` on ({ joint: { start, q: [[x, y, z, w]], p: [[x, y, z]] } }). */
export function poseKeyFields(record) {
	const keys = Object.entries(record?.poseKeys ?? {}).filter(([, rows]) => Array.isArray(rows) && rows.length
		&& rows.every(row => Number.isInteger(row?.frame) && row.frame >= 0 && row.tracks && typeof row.tracks === "object"));
	const motion = Object.entries(record?.poseMotion ?? {}).filter(([, joints]) => joints && Object.keys(joints).length && Object.values(joints).every(isSpan));
	return { ...(keys.length ? { poseKeys: Object.fromEntries(keys) } : {}), ...(motion.length ? { poseMotion: Object.fromEntries(motion) } : {}) };
}
