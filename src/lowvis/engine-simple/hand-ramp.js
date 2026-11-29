// A holding hand's turn comes and goes with the reach. On a hold's frames the hand has the turn that puts its palm on
// the held face (hand-hold.js palmTurn); on the frames before the hold it turns toward that as the reach goes, and
// after a let-go back to the turn the solve gives a free hand, each at a bounded rate. Only that hand's joint turns:
// the wrist stays where it is, so nothing it holds or reaches for moves.
// The turn starts when the reach starts (the wrist moving against the shoulder) and ends at the contact; a reach too
// short for the turn at RATE starts the turn earlier, and a gap too short between a let-go and the next hold is shared
// by the two in proportion (the rate is then passed there).
// rampPlan reads a clip built without the ramps and gives each frame its share; the build after it turns the hands as
// it solves each frame (hand-hold.js rampHand, solve.js), so what rides on a hand or reaches for a place on it goes with it.
import { INDEX as J } from "../rig17.js";
import { len, qConj, qMul, smooth, sub } from "./math.js";

const SIDES = [[J.LeftArm, J.LeftForeArm, J.LeftHand], [J.RightArm, J.RightForeArm, J.RightHand]];
const RATE = 10; // deg per frame (240 deg/s at 24 fps): the most a ramp turns the hand against the forearm, at its middle
const REACH = 36; // frames: the longest reach a turn is spread over (1.5 s)
const MOVING = 0.0015; // m per frame (x the body's scale): a wrist moving against the shoulder faster than this is reaching
const angle = (a, b) => 2 * Math.acos(Math.min(1, Math.abs(a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]))) * 180 / Math.PI;

/** The ramps of clip character `out` (pos, quat: built without them) next to each hold of a hand. palmed[f]: [L, R],
 *  whether that hand has a hold's turn on frame f. s: the body's scale. -> [L, R], each a Map frame -> { D: the hand's
 *  turn against the forearm on the hold's frame next to it, w: 0..1 how far toward it the hand is on that frame } */
export function rampPlan(out, palmed, s) {
	const F = palmed.length, N = out.pos.length / F / 3;
	const P = (f, j) => Array.from(out.pos.subarray((f * N + j) * 3, (f * N + j) * 3 + 3)), Q = (f, j) => Array.from(out.quat.subarray((f * N + j) * 4, (f * N + j) * 4 + 4));
	return SIDES.map(([ja, jf, jh], i) => {
		const ramp = new Map(), runs = [];
		for (let f = 0; f < F; f++) if (palmed[f][i]) { if (runs.length && runs.at(-1).E === f - 1) runs.at(-1).E = f; else runs.push({ T: f, E: f }); }
		const D = f => qMul(qConj(Q(f, jf)), Q(f, jh)), moving = f => len(sub(sub(P(f, jh), P(f, ja)), sub(P(f - 1, jh), P(f - 1, ja)))) > MOVING * s;
		const need = (a, b) => Math.ceil(1.5 * angle(a, b) / RATE);
		for (const r of runs) {
			r.in = r.T > 0 ? need(D(r.T - 1), D(r.T)) : 0;
			if (r.in) { let k = 0; while (k < REACH && r.T - 1 - k > 0 && moving(r.T - 1 - k)) k++; r.in = Math.max(r.in, k); }
			r.out = r.E < F - 1 ? need(D(r.E), D(r.E + 1)) : 0;
		}
		runs.forEach((r, k) => { // share a short gap between a let-go and the next hold (or the clip's ends)
			const from = k ? runs[k - 1].E + 1 : 0, gap = r.T - from, before = k ? runs[k - 1].out : 0;
			if (r.in + before > gap) { const a = Math.round(gap * r.in / (r.in + before)); r.in = a; if (k) runs[k - 1].out = gap - a; }
			if (k === runs.length - 1) r.out = Math.min(r.out, F - 1 - r.E);
		});
		for (const r of runs) {
			for (let n = 1; n <= r.in; n++) ramp.set(r.T - n, { D: D(r.T), w: smooth(1 - n / (r.in + 1)) });
			for (let n = 1; n <= r.out; n++) ramp.set(r.E + n, { D: D(r.E), w: smooth(1 - n / (r.out + 1)) });
		}
		return ramp;
	});
}
