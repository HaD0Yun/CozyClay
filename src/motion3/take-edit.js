// Timing edits on an installed take v3: the take is cut into segments, each playing a SOURCE
// frame range at its own speed (0.1x..4x), and segments can be removed or the take trimmed.
// The edit never touches the compiled take: renderTakeEdit resamples the source arrays (local
// bone quaternions, hips, object tracks) onto the timeline, so undo and reload
// all start from the same untouched source.

const SPEED_MIN = 0.1, SPEED_MAX = 4;
const sourceFrames = segment => segment.sourceEnd - segment.sourceStart + 1;
const timelineFrames = segment => Math.max(1, Math.round(sourceFrames(segment) / segment.speed));

/** Each segment with where it sits on the timeline (inclusive frames). */
function takeEditLayout(edit) {
	let cursor = 0;
	return edit.map(segment => {
		const frames = timelineFrames(segment), item = { ...segment, timelineStart: cursor, timelineEnd: cursor + frames - 1, timelineFrames: frames };
		cursor += frames;
		return item;
	});
}

/** The (fractional) source frame a timeline frame shows. */
function timelineToSource(edit, frame) {
	const layout = takeEditLayout(edit);
	const at = Math.max(0, Math.min(Number.isFinite(frame) ? frame : 0, layout.at(-1).timelineEnd));
	const segment = layout.find(item => at <= item.timelineEnd) ?? layout.at(-1);
	if (segment.timelineFrames <= 1) return segment.sourceStart;
	return segment.sourceStart + ((at - segment.timelineStart) / (segment.timelineFrames - 1)) * (segment.sourceEnd - segment.sourceStart);
}

/** A saved edit checked against a take of `frames` source frames; null when it is not one. */
export function normalizeTakeEdit(value, frames) {
	if (!Array.isArray(value) || !value.length) return null;
	const ok = value.every(segment => segment && typeof segment.id === "string" && Number.isInteger(segment.sourceStart) && Number.isInteger(segment.sourceEnd)
		&& segment.sourceStart >= 0 && segment.sourceStart <= segment.sourceEnd && (!Number.isFinite(frames) || segment.sourceEnd < frames)
		&& Number.isFinite(segment.speed) && segment.speed >= SPEED_MIN && segment.speed <= SPEED_MAX);
	return ok ? value.map(({ id, sourceStart, sourceEnd, speed }) => ({ id, sourceStart, sourceEnd, speed })) : null;
}

function nlerp(out, o, a, ia, b, ib, t) {
	const sign = a[ia] * b[ib] + a[ia + 1] * b[ib + 1] + a[ia + 2] * b[ib + 2] + a[ia + 3] * b[ib + 3] < 0 ? -1 : 1;
	let n = 0;
	for (let k = 0; k < 4; k++) { out[o + k] = a[ia + k] * (1 - t) + b[ib + k] * sign * t; n += out[o + k] ** 2; }
	n = Math.sqrt(n) || 1;
	for (let k = 0; k < 4; k++) out[o + k] /= n;
}

function lerp(out, o, a, ia, b, ib, t, width) {
	for (let k = 0; k < width; k++) out[o + k] = a[ia + k] + (b[ib + k] - a[ia + k]) * t;
}

/** The take as the edit plays it: the same take object when there is no edit. */
export function renderTakeEdit(take) {
	const edit = take && !take.editRendered ? normalizeTakeEdit(take.edit, take.frameCount) : null;
	if (!edit || (edit.length === 1 && edit[0].sourceStart === 0 && edit[0].sourceEnd === take.frameCount - 1 && edit[0].speed === 1)) return take;
	const D = takeEditLayout(edit).at(-1).timelineEnd + 1, B = take.bones.length, F = take.frameCount;
	const at = Array.from({ length: D }, (_, f) => {
		const s = timelineToSource(edit, f), i0 = Math.min(F - 1, Math.floor(s));
		return { i0, i1: Math.min(F - 1, i0 + 1), t: s - i0, near: Math.min(F - 1, Math.round(s)) };
	});
	const rot = new Float32Array(D * B * 4), hips = new Float32Array(D * 3);
	at.forEach(({ i0, i1, t }, f) => {
		for (let b = 0; b < B; b++) nlerp(rot, (f * B + b) * 4, take.rot, (i0 * B + b) * 4, take.rot, (i1 * B + b) * 4, t);
		lerp(hips, f * 3, take.hips, i0 * 3, take.hips, i1 * 3, t, 3);
	});
	const objects = Object.fromEntries(Object.entries(take.objects ?? {}).map(([id, track]) => {
		const next = {};
		if (track.pos) { next.pos = new Float32Array(D * 3); at.forEach(({ i0, i1, t }, f) => lerp(next.pos, f * 3, track.pos, i0 * 3, track.pos, i1 * 3, t, 3)); }
		if (track.quat) { next.quat = new Float32Array(D * 4); at.forEach(({ i0, i1, t }, f) => nlerp(next.quat, f * 4, track.quat, i0 * 4, track.quat, i1 * 4, t)); }
		if (track.lvl) { next.lvl = new Float32Array(D); at.forEach(({ i0, i1, t }, f) => lerp(next.lvl, f, track.lvl, i0, track.lvl, i1, t, 1)); }
		for (const key of ["vis", "hold", "world"]) if (track[key]) { next[key] = new Uint8Array(D); at.forEach(({ near }, f) => { next[key][f] = track[key][near]; }); }
		return [id, next];
	}));
	return { ...take, frameCount: D, frames: D, rot, hips, objects, edit, editRendered: true };
}
