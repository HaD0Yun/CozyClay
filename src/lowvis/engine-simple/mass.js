// The body's centre of mass and its soles: the one segment table the engine weighs a body by (balance.js, and the reach
// assist's balance, low-reach.js). Moved unchanged from balance.js. The centre of mass is the sum of the segments'
// masses at their centres, from a standard table of body segment parameters (the shares of an adult's segments and where
// along each its centre lies); the soles are the toe tip and 60 mm behind the point under the ankle, 90 mm wide.
import { ANKLE_HEIGHT, INDEX as J, REST, TIPS } from "../rig17.js";
import { clamp, qRotate } from "./math.js";

const tipOf = name => TIPS[name].map((v, k) => v - REST[J[name]][k]); // a tip from its joint, in the joint's rest frame
// [share of the body's mass, from, to, where its centre lies from `from`]; a place is a joint or [joint, tip offset]
const SEGMENTS = [
	[0.081, J.Head, [J.Head, tipOf("Head")], 0.5], [0.216, J.Spine2, J.Neck, 0.5], [0.139, J.Spine, J.Spine2, 0.5], [0.142, J.Hips, [J.LeftUpLeg, J.RightUpLeg], 0.5],
	...["Left", "Right"].flatMap(s => [[0.028, J[`${s}Arm`], J[`${s}ForeArm`], 0.436], [0.016, J[`${s}ForeArm`], J[`${s}Hand`], 0.43], [0.006, J[`${s}Hand`], [J[`${s}Hand`], tipOf(`${s}Hand`)], 0.4],
		[0.1, J[`${s}UpLeg`], J[`${s}Leg`], 0.433], [0.0465, J[`${s}Leg`], J[`${s}Foot`], 0.433], [0.0145, J[`${s}Foot`], [J[`${s}Foot`], tipOf(`${s}Foot`)], 0.5]]),
];
const FEET = [J.LeftFoot, J.RightFoot];
// the corners of each sole in the foot's rest frame: the toe tip and 60 mm behind the point under the ankle, 90 mm wide
export const SOLES = ["LeftFoot", "RightFoot"].map(n => [tipOf(n), [0, -ANKLE_HEIGHT, -0.06]].flatMap(o => [1, -1].map(x => [o[0] + x * 0.045, o[1], o[2]])));

/** The centre of mass of a solved pose (world). */
export function centreOf(pose, s) {
	const at = x => (!Array.isArray(x) ? pose.pos[x] : typeof x[1] === "number" ? pose.pos[x[0]].map((v, k) => (v + pose.pos[x[1]][k]) / 2) : pose.pos[x[0]].map((v, k) => v + qRotate(pose.quat[x[0]], x[1])[k] * s));
	const m = [0, 0, 0];
	for (const [w, a, b, t] of SEGMENTS) { const p = at(a), q = at(b); for (let k = 0; k < 3; k++) m[k] += w * (p[k] + (q[k] - p[k]) * t); }
	return m;
}

/** The convex hull of [x, z] points, counter-clockwise (Andrew's monotone chain). */
function hullOf(pts) {
	const s = pts.slice().sort((a, b) => a[0] - b[0] || a[1] - b[1]), cr = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	if (s.length < 3) return s;
	const half = list => { const h = []; for (const q of list) { while (h.length > 1 && cr(h.at(-2), h.at(-1), q) <= 1e-12) h.pop(); h.push(q); } h.pop(); return h; };
	return [...half(s), ...half(s.slice().reverse())];
}

/** How far [x, z] point p must move to lie `margin` inside the hull of pts: [dx, dz], [0, 0] when it does. */
export function moveInside(p, pts, margin) {
	const h = hullOf(pts), n = h.length, seg = (a, b) => { const d = [b[0] - a[0], b[1] - a[1]], l = d[0] ** 2 + d[1] ** 2, t = l ? clamp(((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l) : 0; return [a[0] + d[0] * t, a[1] + d[1] * t]; };
	let near = null, nd = Infinity, depth = Infinity, inward = null, inside = n > 2;
	for (let i = 0; i < n; i++) {
		const a = h[i], b = h[(i + 1) % n], q = seg(a, b), d = Math.hypot(p[0] - q[0], p[1] - q[1]);
		if (d < nd) { nd = d; near = q; }
		if (n < 3) continue;
		const e = [b[0] - a[0], b[1] - a[1]], l = Math.hypot(e[0], e[1]) || 1, side = (e[0] * (p[1] - a[1]) - e[1] * (p[0] - a[0])) / l; // > 0: on the inner side of this edge
		if (side < 0) inside = false;
		if (side < depth) { depth = side; inward = [-e[1] / l, e[0] / l]; }
	}
	if (inside) return depth >= margin ? [0, 0] : [inward[0] * (margin - depth), inward[1] * (margin - depth)];
	if (nd < 1e-12) return [0, 0];
	const k = n < 3 ? 1 : (nd + margin) / nd;
	return [(near[0] - p[0]) * k, (near[1] - p[1]) * k];
}

/** The corners of foot i's sole in pose P (world). */
export const cornersOf = (P, i, s) => SOLES[i].map(o => { const d = qRotate(P.quat[FEET[i]], o); return P.pos[FEET[i]].map((v, k) => v + d[k] * s); });
