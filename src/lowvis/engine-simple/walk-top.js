// How fast a walk goes (gait.js): its step at a speed from the captured walks, and the fastest walk those steps make.
import { clamp } from "./math.js";

export const WALK_STRIDE = 0.75; // m: the longest step of a walk of a body of scale 1 (gait.js GAIT.walk.maxStride)
const WALK_RATE = 130; // steps a minute: the most the captured walks take
// Walking step length at v m/s: the captured walks step 63.7 + 32.2 v times a minute.
export const walkStep = (v, max) => clamp(v * 60 / clamp(63.7 + 32.2 * v, 80, WALK_RATE), 0.25, max);
// The fastest walk of a body of scale 1 (m/s): its longest step at the captured walks' top step rate. A walk asked to
// go faster takes more steps a minute than any captured walk.
export const WALK_TOP = WALK_STRIDE * WALK_RATE / 60;
// Frames a walk of L metres (scale 1) needs from a stand to a stand at no more than WALK_TOP: its steady part, and 12
// more for its speed-up and slow-down (pace.js warp: each takes at most 12 frames and covers half the ground it would at
// the steady speed; under 36 frames each takes a third of the move, which needs no more than this).
export const walkFrames = L => Math.ceil(L * 24 / WALK_TOP + 12);
// gait.js travel: a turn of Nt frames before or at the end of a leg (s: { kind, N: its frames }, L metres at scale 1) is
// made on the spot while the frames left still hold the leg at a walk, and for a push (its low stance does not turn as
// it goes); else the body turns as it walks.
export const turnOnSpot = (s, L, Nt) => s.kind === "push" || s.N - Nt >= walkFrames(L);
