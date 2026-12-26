import { CatmullRomCurve3, Vector3 } from "three";

const STEPS = 4;
const STRAIGHT = 0.03, CORNER = 1; // radians: a bend that nobody sees, and one that is an edge and stays one

/** The curve through the points of a stroke, with more of them where it bends. */
export function curved(points) {
	const all = points.map((point) => new Vector3(...point)), round = all.length > 3 && all[0].distanceTo(all.at(-1)) < 1e-3;
	if (round) all.pop();
	if (all.length < 3) return points;
	const curve = new CatmullRomCurve3(all, round, "centripetal"), n = all.length, parts = round ? n : n - 1, out = [];
	const at = (i) => all[round ? (i + n) % n : Math.max(0, Math.min(n - 1, i))], a = new Vector3(), b = new Vector3();
	const bends = (i) => a.subVectors(at(i), at(i - 1)).lengthSq() && b.subVectors(at(i + 1), at(i)).lengthSq() ? a.angleTo(b) : 0;
	for (let i = 0; i < parts; i++) {
		const bend = Math.max(bends(i), bends(i + 1)), steps = bend > STRAIGHT && bend < CORNER ? STEPS : 1;
		for (let k = 0; k < steps; k++) out.push(k ? curve.getPoint((i + k / steps) / parts) : at(i));
	}
	return [...out, at(parts)];
}
