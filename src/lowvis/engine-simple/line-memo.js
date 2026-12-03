// The steps of a line (line.js step) kept over the builds of one clip (engine.js buildClip builds it up to six times:
// carry.js, hand-hold.js): a step whose every input is the one a step of an earlier build had, to the bit, ends as that
// one ended; its result is copied, not worked out again. The inputs are all a step reads: the line's points, speeds and
// numbers, its fastened points, the solids, the damping and the segment lengths. Nothing else is kept between clips.
let kept = null;

/** Runs build() with steps kept for its length only (nested: each its own). */
export function keepSteps(build) {
	const was = kept;
	kept = new Map();
	try { return build(); } finally { kept = was; }
}

const same = (a, b) => { if (a.length !== b.length) return false; for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) return false; return true; };
/** The numbers of a step's inputs other than the line's points and speeds, in one order. */
function inputsOf(l, pins, solids, damp, len) {
	const out = [l.N, l.seg, l.R, damp, pins.size, solids.length, len ? len.length : -1];
	for (const [i, p] of pins) out.push(i, p[0], p[1], p[2]);
	for (const s of solids) out.push(s.r, ...s.c.slice(0, 3), ...s.q.slice(0, 4), ...s.iq.slice(0, 4), ...s.h.slice(0, 3));
	if (len) for (let i = 0; i < len.length; i++) out.push(len[i]);
	return out;
}

/** step(l, pins, solids, damp, len) (line.js), or its kept result where `key` (the line, the frame and the step of it)
 *  had the same inputs in an earlier build of this clip. */
export function keptStep(step, key, l, pins, solids, damp, len) {
	if (!kept) return step(l, pins, solids, damp, len);
	const e = kept.get(key), ins = inputsOf(l, pins, solids, damp, len);
	if (e && same(e.x0, l.x) && same(e.v0, l.v) && same(e.ins, ins)) { l.x.set(e.x1); l.v.set(e.v1); return; }
	const x0 = l.x.slice(), v0 = l.v.slice();
	step(l, pins, solids, damp, len);
	kept.set(key, { x0, v0, ins, x1: l.x.slice(), v1: l.v.slice() });
}
