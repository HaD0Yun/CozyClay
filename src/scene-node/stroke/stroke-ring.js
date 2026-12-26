import { Box3, Vector3 } from "three";

const LONG = 5; // times as long as wide: such a ring was not meant to lie level

/**
 * A ring drawn round a thing, as a level hoop at the height where the thing is in its middle: the depth of each point, or null
 * when the ring does not go round the thing that way.
 */
export function hoop(field, sights, thing) {
	const box = new Box3().setFromObject(thing), middle = box.getCenter(new Vector3()), around = new Box3(), off = new Vector3();
	const dir = sights.reduce((sum, { ray }) => sum.add(ray.dir), new Vector3()).normalize(), flat = dir.x ** 2 + dir.z ** 2;
	const reach = ({ ray }, high) => (high - ray.origin.y) / ray.dir.y;
	let high = middle.y, points;
	// A hoop that lies too far away comes nearer when it is raised.
	for (let round = 0; round < 6; round++) {
		if (!sights.every((sight) => reach(sight, high) > 0)) return null;
		points = sights.map((sight) => sight.ray.origin.clone().addScaledVector(sight.ray.dir, reach(sight, high)));
		around.setFromPoints(points).getCenter(off).sub(middle);
		if (round < 5) high = Math.max(box.min.y + field.lift, Math.min(high - (off.x * dir.x + off.z * dir.z) / flat * dir.y, box.max.y));
	}
	let turned = 0;
	for (let i = 0; i < points.length; i++) {
		const point = points[i], last = points[i - 1];
		if (reach(sights[i], high) > sights[i].end || field.distance(point) < field.lift || (last && !field.clear(last, point))) return null;
		const turn = last ? Math.atan2(point.z - middle.z, point.x - middle.x) - Math.atan2(last.z - middle.z, last.x - middle.x) : 0;
		turned += turn - Math.round(turn / (2 * Math.PI)) * 2 * Math.PI;
	}
	const { x, z } = around.getSize(off);
	return Math.abs(turned) > 5.5 && Math.max(x, z) < LONG * Math.min(x, z) ? sights.map((sight) => reach(sight, high)) : null;
}
