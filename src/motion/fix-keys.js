// Fix keys: hand edits of an installed take as plain keyframes on a body part (Pose mode's Fix, domains/motion/fix-islands.js,
// TimelineFixIslands.jsx). A track's fix keys (`key.fix.kf`) are either POSE keys (the limb as it was dragged at that frame)
// or REST keys (`fix.rest`: the take itself, no pose stored). At a frame the track plays
//   between a rest key and a pose key: the take plus the key's own correction (its delta over the take's pose at the key
//     frame), eased in by weight w from 0 at the rest key to 1 at the pose key, so the take's own motion carries through;
//   between two pose keys: the keyed poses themselves, eased from one to the next (the take's motion of that limb is
//     replaced there), and before the first / after the last key the nearest key holds.
// So: rest, pose, rest is one correction that eases in and out; two pose keys with the same pose hold it between them;
// more pose keys shape the motion frame by frame.
// The first drag on a part adds its own rest keys KEY_EASE frames each side; every mark after that is one key.
// Pure: ik.js (ikEvaluate), the motion owner and the node tests import it.

const smooth = (t) => t * t * (3 - 2 * t);
const isFixKey = (key) => Boolean(key?.fix?.kf);
export const isRestKey = (key) => Boolean(key?.fix?.kf && key.fix.rest);

/** What `trackId` plays at `frame` from its fix keys: { w, sampled, delta }, or null when the track has no fix keys (or
 * mixes in other keys: those keep the older paths). `delta` is the pose key to ease in as a correction over the take
 * (between a rest key and a pose key); otherwise `sampled` is the keyed pose in ikEvaluate's absolute shape (null when w is 0).
 * An ikState showing the original take (`fixView: "original"`) weighs 0. */
export function fixKeySample(keys, trackId, frame, ikState = null, trackEntries = null) {
	let prev = null, next = null;
	const entries = trackEntries ?? [...keys].flatMap(([at, row]) => {
		const key = row.get(trackId);
		return key ? [[at, key]] : [];
	});
	for (const [at, key] of entries) {
		if (!key) continue;
		if (!isFixKey(key)) return null;
		if (at <= frame && (!prev || at > prev.at)) prev = { at, key };
		if (at >= frame && (!next || at < next.at)) next = { at, key };
	}
	if (!prev && !next) return null;
	const a = prev ?? next, b = next ?? prev, t = b.at === a.at ? 0 : smooth((frame - a.at) / (b.at - a.at));
	const wa = isRestKey(a.key) ? 0 : 1, wb = isRestKey(b.key) ? 0 : 1, w = ikState?.fixView === "original" ? 0 : wa + (wb - wa) * t;
	if (w <= 0) return { w: 0, sampled: null, delta: null };
	if (wa !== wb) return { w, sampled: null, delta: wa ? a.key : b.key };
	// the pose on each side of the frame: a rest key has none, so its neighbour's pose is the one the weight eases
	const pa = wa ? a.key : b.key, pb = wb ? b.key : a.key;
	if (pa === pb) return { w, delta: null, sampled: { q: pa.q, p: pa.p, chainP: pa.chainP, chainPWeight: 1, keepTranslations: pa.keepTranslations === true } };
	return { w, delta: null, sampled: {
		q: pa.q && pb.q ? pa.q.map((q, i) => (pb.q[i] ? q.clone().slerp(pb.q[i], t) : q)) : (pa.q ?? pb.q ?? null),
		p: pa.p && pb.p ? pa.p.clone().lerp(pb.p, t) : (pa.p ?? pb.p ?? null),
		chainP: pa.chainP && pb.chainP ? pa.chainP.map((p, i) => p.clone().lerp(pb.chainP[i], t)) : (pa.chainP ?? pb.chainP), chainPWeight: 1,
		keepTranslations: pa.keepTranslations === true || pb.keepTranslations === true,
	} };
}
