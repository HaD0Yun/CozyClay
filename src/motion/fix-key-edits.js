// Editing the fix keys of a posed body (how they play: fix-keys.js), one body part at a time. A key is made where a
// limb is dragged; where the body moves by itself the change eases in and out over KEY_EASE frames on each side, up to
// the rest keys set there, and moving those makes the ease longer or shorter.
// Pure: every function changes the decoded keys, Map(frame -> Map(track -> key)), it is given.
import { isRestKey } from "./fix-keys.js";

const KEY_EASE = 6;
const PARTS = ["head", "torso", "leftArm", "rightArm", "leftLeg", "rightLeg"];
const PART_OF = { neck: "head", head: "head", hips: "torso", spine: "torso", chest: "torso" };
/** The part of the body a track belongs to; hands, elbows and shoulders are the arm of their side. */
const partOf = track => PART_OF[track] ?? (/^left/.test(track) ? "left" : "right") + (/Foot|Knee|Leg$/.test(track) ? "Leg" : "Arm");

const setAt = (keys, frame, track, key) => { if (!keys.has(frame)) keys.set(frame, new Map()); keys.get(frame).set(track, key); };
const dropAt = (keys, frame, track) => { const entry = keys.get(frame); if (entry?.delete(track) && !entry.size) keys.delete(frame); };
const framesOf = (keys, track) => [...keys].filter(([, entry]) => entry.has(track)).map(([frame]) => frame).sort((a, b) => a - b);
const tracksOf = (keys, part, at) => [...new Set((at === undefined ? [...keys.values()] : [keys.get(at) ?? new Map()]).flatMap(entry => [...entry.keys()]))]
	.filter(track => part === null || partOf(track) === part);
const restKey = () => ({ q: null, p: null, fix: { kf: true, rest: true } });
const restAt = (keys, frame, track) => isRestKey(keys.get(frame).get(track));

/** A rest key with no pose beside it says nothing. */
function tidy(keys, tracks) {
	for (const track of tracks) {
		const frames = framesOf(keys, track), idle = frames.filter((frame, i) => [frame, frames[i - 1], frames[i + 1]].every(at => at === undefined || restAt(keys, at, track)));
		for (const frame of idle) dropAt(keys, frame, track);
	}
}

/** Key the parts in `posed` (Map(track -> key)) at `at`. `eases`: the body moves by itself, so the change comes in and goes out again. */
export function keyPose(keys, at, posed, { last, eases }) {
	// A side without a key, or with a rest key far off, gets a rest key of its own; a pose key there is left to lead over.
	const ease = (track, pose) => {
		for (const way of eases ? [-1, 1] : []) {
			const frames = framesOf(keys, track), next = frames[frames.indexOf(pose) + way], frame = Math.max(0, Math.min(last, pose + way * KEY_EASE));
			if (frame !== pose && (next === undefined || (restAt(keys, next, track) && Math.abs(next - pose) > KEY_EASE))) setAt(keys, frame, track, restKey());
		}
	};
	for (const [track, key] of posed) {
		// Keys from before there were rest keys become pose keys with a blend of their own.
		const plain = framesOf(keys, track).filter(frame => !keys.get(frame).get(track).fix);
		for (const frame of plain) keys.get(frame).get(track).fix = { kf: true };
		for (const frame of plain) ease(track, frame);
		setAt(keys, at, track, { ...key, fix: { kf: true } });
		ease(track, at);
	}
}

/** Move the keys a part has at `from` toward `to`, or copy them there. A pose key takes the rest keys beside it along, so its
 * ease keeps its length; a copy pushes the one ahead past it, and the pose holds between the two. A rest key moves alone.
 * Nothing passes another key: the move stops one frame short of it. */
export function moveKeys(keys, part, from, to, { last, copy = false }) {
	const way = Math.sign(to - from), plans = way ? tracksOf(keys, part, from).map(track => {
		const frames = framesOf(keys, track), here = frames.indexOf(from);
		const beside = step => frames[here + step] !== undefined && restAt(keys, frames[here + step], track) ? [frames[here + step]] : [];
		const carried = restAt(keys, from, track) ? [] : copy ? beside(way) : [...beside(-1), ...beside(1)];
		const lead = way > 0 ? Math.max(from, ...carried) : Math.min(from, ...carried);
		const beyond = frames.filter(frame => way > 0 ? frame > lead : frame < lead);
		const stop = way > 0 ? Math.min(last + 1, ...beyond) : Math.max(-1, ...beyond);
		return { track, moving: copy ? carried : [from, ...carried], room: Math.abs(stop - lead) - 1 };
	}) : [];
	const shift = plans.length ? way * Math.min(Math.abs(to - from), ...plans.map(({ room }) => room)) : 0;
	if (!shift) return false;
	for (const { track, moving } of plans) {
		const source = keys.get(from).get(track), lifted = moving.map(frame => [frame, keys.get(frame).get(track)]);
		for (const [frame] of lifted) dropAt(keys, frame, track);
		for (const [frame, key] of lifted) setAt(keys, frame + shift, track, key);
		if (copy) setAt(keys, from + shift, track, { ...source, fix: { ...source.fix } });
	}
	return true;
}

export function removeKeys(keys, part, frame) {
	const tracks = tracksOf(keys, part, frame);
	for (const track of tracks) dropAt(keys, frame, track);
	tidy(keys, tracks);
	return tracks.length > 0;
}

/** From `frame` on (or up to it) the part moves by itself again. */
export function addRest(keys, part, frame) {
	const tracks = tracksOf(keys, part).filter(track => !keys.get(frame)?.has(track));
	for (const track of tracks) setAt(keys, frame, track, restKey());
	return tracks.length > 0;
}

/** The keys of the part (null: all) apart from the others, and the frames they reach: { taken, left, start, end }. */
export function takeKeys(keys, part, last) {
	const taken = new Map(), left = new Map();
	for (const [frame, entry] of keys) for (const [track, key] of entry) setAt(part === null || partOf(track) === part ? taken : left, frame, track, key);
	// A track that starts (ends) with a pose holds it back to the first (on to the last) frame.
	const ends = tracksOf(taken, null).map(track => {
		const frames = framesOf(taken, track), first = frames[0], final = frames.at(-1);
		return [restAt(taken, first, track) ? first : 0, restAt(taken, final, track) ? final : last];
	});
	return { taken, left, start: Math.min(...ends.map(([first]) => first)), end: Math.max(...ends.map(([, final]) => final)) };
}

const isPoseRow = row => Object.values(row.tracks).some(key => !key.fix?.rest);
/** The frames of stored key rows that hold a pose. */
export const poseFrames = rows => rows.filter(isPoseRow).map(row => row.frame);

/** Stored key rows by part, in the order of the body: [{ part, dots: [{ frame, rest }] }]. */
export function partRows(rows) {
	const found = new Map();
	for (const { frame, tracks } of rows) for (const [track, key] of Object.entries(tracks)) {
		const part = partOf(track), dots = found.get(part) ?? found.set(part, new Map()).get(part);
		dots.set(frame, (dots.get(frame) ?? true) && Boolean(key.fix?.rest));
	}
	return PARTS.filter(part => found.has(part)).map(part => ({ part, dots: [...found.get(part)].map(([frame, rest]) => ({ frame, rest })).sort((a, b) => a.frame - b.frame) }));
}
