import { Box3, DoubleSide, Ray, Sphere, Vector3 } from "three";

const LIFT = 0.015; // metres: a line never lies in a surface, it would flicker there
const FAR = 500;

/** What the lines of sight through a stroke meet. `floor` is the height of the ground. A line of sight is { origin, dir }. */
export function strokeField({ guides, walls }, { floor = 0 } = {}) {
	const ray = new Ray(), at = new Vector3(), way = new Vector3(), found = { point: new Vector3() };
	const around = guides ? guides.getBoundingBox(new Box3()).getBoundingSphere(new Sphere()) : null;

	function hits({ origin, dir }) {
		if (!guides) return [];
		ray.set(origin, dir);
		const rows = guides.raycast(ray, DoubleSide).map(({ distance: t, face }) => ({ t, enters: face.normal.dot(dir) < 0, face })).sort((a, b) => a.t - b.t);
		// Along an edge both triangles answer.
		return rows.filter((row, i) => !i || row.t - rows[i - 1].t > 1e-5 || row.enters !== rows[i - 1].enters);
	}

	/** The thing a hit is on. Its parts are one thing. */
	const thingAt = ({ face }) => guides.rowOf(face.a).root;
	/** The mesh or bone nearest to a point, with the thing it is part of: { node, root }. */
	const partAt = (point) => guides.partOf(guides.geometry.index.getX(guides.closestPointToPoint(point, found).faceIndex * 3));

	/** Where that line of sight ends: just before a wall or the ground. */
	function end({ origin, dir }) {
		ray.set(origin, dir);
		let t = walls?.raycastFirst(ray, DoubleSide)?.distance ?? Infinity;
		if (origin.y > floor && dir.y < 0) t = Math.min(t, (floor - origin.y) / dir.y);
		return t < FAR ? t - LIFT / Math.max(0.1, Math.abs(dir.y)) : Infinity;
	}

	/** How far a point is from the nearest thing. With `out`, also the direction away from it. */
	function distance(point, out) {
		if (!guides) return Infinity;
		const d = guides.closestPointToPoint(point, found)?.distance ?? Infinity;
		out?.subVectors(point, found.point).normalize();
		return d;
	}

	/** How close a line of sight that meets nothing comes to a thing. */
	function closest({ origin, dir }, limit) {
		if (!guides) return Infinity;
		const last = Math.min(limit, origin.distanceTo(around.center) + around.radius);
		let near = Infinity;
		for (let t = 0, i = 0; t < last && i < 160; i++) {
			const d = distance(at.copy(origin).addScaledVector(dir, t));
			near = Math.min(near, d);
			t += Math.max(d - near, near * 0.1, LIFT); // before that nothing can be closer than what was found
		}
		return near;
	}

	/** From a surface at `from`, along the line of sight (`way` 1) or back along it (-1), to the first point that is `h` away
	 * from every thing. Null when `to` comes first. */
	function offSurface({ origin, dir }, from, direction, h, to) {
		let t = from;
		for (let i = 0; i < 64; i++) {
			const d = distance(at.copy(origin).addScaledVector(dir, t));
			if (d >= h * 0.99) return t;
			t += direction * Math.max(h - d, h * 0.02);
			if ((to - t) * direction <= 0) return null;
		}
		return t;
	}

	/** Whether nothing stands between two points. */
	function clear(a, b) {
		const length = way.subVectors(b, a).length();
		if (!guides || length < 1e-6) return true;
		ray.set(a, way.divideScalar(length));
		return !(guides.raycastFirst(ray, DoubleSide)?.distance < length);
	}

	return { hits, thingAt, partAt, end, distance, closest, offSurface, clear, lift: LIFT, size: around?.radius ?? 0 };
}
