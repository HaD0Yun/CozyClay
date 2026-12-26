import { CatmullRomCurve3, Vector3 } from "three";

const STEPS = 4;
const STRAIGHT = 0.03, CORNER = 1; // radians: a bend that nobody sees, and one that is an edge and stays one

/** The curve through the points of a stroke, with more of them where it bends. */
function curved(points) {
	const all = points.map((point) => new Vector3(...point)), round = all.length > 3 && all[0].distanceTo(all.at(-1)) < 1e-3;
	if (round) all.pop();
	if (all.length < 3) return all;
	const curve = new CatmullRomCurve3(all, round, "centripetal"), n = all.length, parts = round ? n : n - 1, out = [];
	const at = (i) => all[round ? (i + n) % n : Math.max(0, Math.min(n - 1, i))], a = new Vector3(), b = new Vector3();
	const bends = (i) => a.subVectors(at(i), at(i - 1)).lengthSq() && b.subVectors(at(i + 1), at(i)).lengthSq() ? a.angleTo(b) : 0;
	for (let i = 0; i < parts; i++) {
		const bend = Math.max(bends(i), bends(i + 1)), steps = bend > STRAIGHT && bend < CORNER ? STEPS : 1;
		for (let k = 0; k < steps; k++) out.push(k ? curve.getPoint((i + k / steps) / parts) : at(i));
	}
	return [...out, at(parts)];
}

const TIP = 0.25; // how wide a tip is
const REACH = 9, MOST = 0.2; // it widens over so many points of the stroke, which the hand drew at even steps, but no more than this share
const PIECES = 64;

const lengthOf = (points) => points.slice(1).reduce((sum, point, i) => sum + point.distanceTo(points[i]), 0);

/** The line through the points of a stroke with a tip at both ends, as a brush leaves it: `{ points, widths }`, a width from TIP
 * to 1 for each point. A ring has no ends. */
export function ropeOf(stroke) {
	const line = curved(stroke), length = lengthOf(line), points = [line[0]], along = [0];
	for (let i = 1; i < line.length; i++) {
		const gap = line[i].distanceTo(line[i - 1]), parts = Math.max(1, Math.ceil(gap / length * PIECES)), from = along.at(-1);
		for (let k = 1; k <= parts; k++) {
			points.push(k === parts ? line[i] : line[i - 1].clone().lerp(line[i], k / parts));
			along.push(from + gap * k / parts);
		}
	}
	const round = line.length > 3 && line[0].distanceTo(line.at(-1)) < 1e-3, all = stroke.map((point) => new Vector3(...point));
	const [first, last] = [all.slice(0, REACH), all.slice(-REACH)].map((end) => Math.min(lengthOf(end), length * MOST) || 1);
	return { points, widths: along.map((at) => {
		const share = Math.min(1, at / first, (length - at) / last);
		return round ? 1 : TIP + (1 - TIP) * (1 - (1 - Math.max(0, share)) ** 2);
	}) };
}
