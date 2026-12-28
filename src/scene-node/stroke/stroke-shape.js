import { CatmullRomCurve3, Vector3 } from "three";

const STEPS = 4;
const STRAIGHT = 0.03, CORNER = 1; // radians: a bend that nobody sees, and one that is an edge and stays one

/** The curve through the points of a stroke, with more of them where it bends. */
function curved(points) {
	const all = points.map((point) => new Vector3(...point)), round = all.length > 3 && all[0].distanceTo(all.at(-1)) < 1e-3;
	if (round) all.pop();
	if (all.length < 3) return all;
	const n = all.length, parts = round ? n : n - 1, out = [];
	const at = (i) => all[round ? (i + n) % n : Math.max(0, Math.min(n - 1, i))], a = new Vector3(), b = new Vector3();
	const bends = (i) => a.subVectors(at(i), at(i - 1)).lengthSq() && b.subVectors(at(i + 1), at(i)).lengthSq() ? a.angleTo(b) : 0;
	const segmentBends = new Array(parts);
	let smooth = false;
	for (let i = 0; i < parts; i++) {
		const bend = Math.max(bends(i), bends(i + 1));
		segmentBends[i] = bend;
		smooth ||= bend > STRAIGHT && bend < CORNER;
	}
	const curve = smooth ? new CatmullRomCurve3(all, round, "centripetal") : null;
	for (let i = 0; i < parts; i++) {
		const bend = segmentBends[i], steps = bend > STRAIGHT && bend < CORNER ? STEPS : 1;
		for (let k = 0; k < steps; k++) out.push(k ? curve.getPoint((i + k / steps) / parts) : at(i));
	}
	return [...out, at(parts)];
}

const TIP = 0.25; // how wide a tip is
const REACH = 9, MOST = 0.2; // it widens over so many points of the stroke, which the hand drew at even steps, but no more than this share
const PIECES = 64;

const lengthOf = (points) => points.slice(1).reduce((sum, point, i) => sum + point.distanceTo(points[i]), 0);
const lengthOfRaw = (points, from, to) => {
	let length = 0;
	for (let i = from + 1; i < to; i++) {
		const a = points[i - 1], b = points[i];
		length += Math.sqrt((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2 + (b[2] - a[2]) ** 2);
	}
	return length;
};

/** The line through the points of a stroke with a tip at both ends, as a brush leaves it: `{ points, widths }`, a width from TIP
 * to 1 for each point. A ring has no ends. `previous` lets a live rope keep its output vectors and width buffers. */
export function ropeOf(stroke, previous = null) {
	const line = curved(stroke), length = lengthOf(line), points = [], along = [0];
	const oldPoints = previous?.points ?? [];
	const add = (point) => {
		const old = oldPoints[points.length];
		points.push(old ? old.set(point.x, point.y, point.z) : point);
	};
	add(line[0]);
	for (let i = 1; i < line.length; i++) {
		const gap = line[i].distanceTo(line[i - 1]), parts = Math.max(1, Math.ceil(gap / length * PIECES)), from = along.at(-1);
		for (let k = 1; k <= parts; k++) {
			if (k === parts) add(line[i]);
			else {
				const old = oldPoints[points.length], share = k / parts, fromPoint = line[i - 1], toPoint = line[i];
				points.push(old ? old.set(fromPoint.x + (toPoint.x - fromPoint.x) * share, fromPoint.y + (toPoint.y - fromPoint.y) * share, fromPoint.z + (toPoint.z - fromPoint.z) * share) : fromPoint.clone().lerp(toPoint, share));
			}
			along.push(from + gap * k / parts);
		}
	}
	const end = stroke.at(-1), dx = stroke[0][0] - end[0], dy = stroke[0][1] - end[1], dz = stroke[0][2] - end[2];
	const round = stroke.length > 3 && Math.sqrt(dx * dx + dy * dy + dz * dz) < 1e-3;
	const first = Math.min(lengthOfRaw(stroke, 0, Math.min(REACH, stroke.length)), length * MOST) || 1;
	const lastFrom = Math.max(0, stroke.length - REACH);
	const last = Math.min(lengthOfRaw(stroke, lastFrom, stroke.length), length * MOST) || 1;
	const widths = previous?.widths?.length === along.length ? previous.widths : new Array(along.length);
	for (let i = 0; i < along.length; i++) {
		const at = along[i], share = Math.min(1, at / first, (length - at) / last);
		widths[i] = round ? 1 : TIP + (1 - TIP) * (1 - (1 - Math.max(0, share)) ** 2);
	}
	const pairLength = Math.max(0, (widths.length - 1) * 2);
	const widthPairs = previous?.widthPairs?.length === pairLength ? previous.widthPairs : new Float32Array(pairLength);
	for (let i = 0; i + 1 < widths.length; i++) {
		widthPairs[i * 2] = widths[i];
		widthPairs[i * 2 + 1] = widths[i + 1];
	}
	return { points, widths, widthPairs };
}
