// What the travel line tells of a walk faster than a walk (measure.mjs travel): measured on the clip, against the fastest
// walk of the body (engine-simple/walk-top.js).
import { JOINT_COUNT } from "../rig17.js";
import { WALK_TOP, walkFrames } from "../engine-simple/walk-top.js";

const m2 = v => v.toFixed(2);
const FAST_WALKS = 6; // walks of one character told with their numbers; the ones after are named by their frame
// A walk action of character c over frames a..b that goes faster than a walk: the most its Hips joint covers on the
// floor in a second (a whole gait cycle or more, so the hips' sway cancels; its frames when fewer), against the fastest
// walk of its body (WALK_TOP times its scale); else null. -> { a, most, span (frames measured), top, d (its ground),
// has (its frames), need (the frames that ground needs at a walk from a stand to a stand, walkFrames) }
function pastWalk(c, a, b, fps) {
	const s = c.scale ?? 1, top = WALK_TOP * s, step = [];
	for (let f = a + 1; f <= b; f++) { const p = f * JOINT_COUNT * 3, q = p - JOINT_COUNT * 3; step.push(Math.hypot(c.pos[p] - c.pos[q], c.pos[p + 2] - c.pos[q + 2])); }
	const w = Math.min(fps, step.length);
	let most = 0;
	for (let k = 0; k + w <= step.length; k++) most = Math.max(most, step.slice(k, k + w).reduce((x, y) => x + y, 0) / w * fps);
	if (!w || most <= top * 1.05) return null; // the Hips joint's sway: a walk at the top goes up to 3 % over it in some second
	const d = step.reduce((x, y) => x + y, 0);
	return { a, most, span: w, top, d, has: b - a, need: walkFrames(d / s) };
}
/** The walk actions of a stretch of travel (body: the character's body actions in frame order; the stretch runs from
 *  frame a to frame b) that go faster than a walk, each as the line tells it; each walk runs to the next body action
 *  (the clip's last frame, F - 1, at most). Not a walk the body makes on a prop that moves (moving: their ids; its
 *  ground is the prop's too) nor a lunge (steps under 2). seen: { n } counts the character's walks told so far in this
 *  answer (measure.mjs travel makes one per character): the first is told in full, the next FAST_WALKS - 1 with their
 *  numbers only, the rest by their frame. */
export function fastWalks(c, body, a, b, F, fps, seen, moving) {
	const out = [];
	body.forEach((x, k) => {
		if (x[1] !== "walk" || x[0] < a || x[0] >= b || moving.has(x[2]?.on) || x[2]?.steps < 2) return;
		const w = pastWalk(c, x[0], Math.min(F - 1, body[k + 1]?.[0] ?? F - 1), fps);
		if (!w) return;
		// the frames it needs are named for a walk whose pace is the engine's (no count, stepFrames, ease, burst or facing) and that has fewer
		const o = x[2] ?? {}, short = w.has < w.need && o.steps == null && o.stepFrames == null && o.ease == null && !o.burst && o.facing == null;
		const over = w.span < fps ? `its ${w.span} frames` : "its fastest second";
		const n = seen.n++;
		if (!n) out.push(`the walk at f${w.a} goes faster than a walk: ${m2(w.most)} m/s over ${over}, a walk's top ${m2(w.top)} m/s${short ? `; its ${m2(w.d)} m need ${w.need} frames at a walk from a stand to a stand (it has ${w.has}), or run` : ""}`);
		else if (n < FAST_WALKS) out.push(`also the walk at f${w.a}: ${m2(w.most)} m/s over ${over}${short ? `, its ${m2(w.d)} m need ${w.need} frames (it has ${w.has})` : ""}`);
		else out.push(`also the walk at f${w.a}${n === FAST_WALKS ? ` (numbers: for a character's first ${FAST_WALKS})` : ""}`);
	});
	return out;
}
