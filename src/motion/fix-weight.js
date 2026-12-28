// Fix islands: a hand correction of one frame of an installed take (Pose mode's Fix, domains/motion/fix-islands.js).
// An island is the IK keys at one frame whose track keys carry `fix` = { id, takeId, before, after }: delta keys over the
// take (baseQ / basePos, the take's own pose at that frame), so evaluation is take pose + delta * weight(frame) and a new
// take keeps the same corrections. The weight is 1 on the key frame and eases smoothly to 0 across `before` frames back
// and `after` frames on; outside [frame - before, frame + after] it is exactly 0, so those frames are the take untouched.
// A HELD fix (`fix.hold` = { in, out }) keeps the keyed pose itself across its band: weight 1 from the key out to the last
// `in` / `out` frames of each side, which ease to 0 (0 = no ease, the band runs to the take's first or last frame), and
// ik.js applies the key's own rotations there instead of the delta, so the limb stays as posed while the take moves on.
// Pure: ik.js (ikEvaluate) and the node tests import it.

const smooth = (t) => t * t * (3 - 2 * t);

const islandWeight = (fix, back, gap, reach) => {
	if (!fix.hold) return smooth(1 - gap / (reach + 1));
	const ease = Math.min(reach, back ? fix.hold.in : fix.hold.out), plateau = reach - ease;
	return gap <= plateau ? 1 : smooth(1 - (gap - plateau) / (ease + 1));
};

/** Whether the fix that weighs most on `trackId` at `frame` is a held one (ik.js: apply the keyed pose, not the delta). */
export function fixHeld(keys, trackId, frame, trackEntries = null) {
	let best = 0, held = false;
	const entries = trackEntries ?? [...keys].flatMap(([at, row]) => {
		const key = row.get(trackId);
		return key ? [[at, key]] : [];
	});
	for (const [at, key] of entries) {
		const fix = key.fix;
		if (!fix) continue;
		const gap = Math.abs(frame - at), reach = frame < at ? fix.before : fix.after;
		if (gap > reach) continue;
		const weight = islandWeight(fix, frame < at, gap, reach);
		if (weight > best) { best = weight; held = Boolean(fix.hold); }
	}
	return held;
}

/** The island weight of `trackId` at `frame`, or null when the track has no fix key (or mixes in plain keys: those
 * keep the regular correction weight). An ikState showing the original take (`fixView: "original"`) weighs 0. */
export function fixWeight(keys, trackId, frame, ikState = null, trackEntries = null) {
	let found = false, best = 0;
	const entries = trackEntries ?? [...keys].flatMap(([at, row]) => {
		const key = row.get(trackId);
		return key ? [[at, key]] : [];
	});
	for (const [at, key] of entries) {
		if (!key) continue;
		if (!key.fix) return null;
		found = true;
		const gap = Math.abs(frame - at), reach = frame < at ? key.fix.before : key.fix.after;
		if (gap <= reach) best = Math.max(best, islandWeight(key.fix, frame < at, gap, reach));
	}
	if (!found) return null;
	return ikState?.fixView === "original" ? 0 : best;
}

/** The frames of each part's plain (non-fix) keys: Map(part -> sorted frames). */

/** The corrections of a stored layer's IK key rows (motion-intent-codec.js shape), in frame order, for A/B, the original
 * ghost and Send fixes: { id, takeId, frame, before, after, start, end, tracks } with [start, end] clamped to the
 * timeline. A fix key (fix-keys.js) is one per pose key and reaches to its tracks' neighbouring keys; rest keys are none. */

/** Every bone's local transform under `rig`, by node (a rig may hold two skeletons with the same bone names), and back. */
