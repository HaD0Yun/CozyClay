// Every way that something takes over the floor, for the Top-View: the routes drawn for objects, and where the scene's code
// or a take leads objects and people.
import { castAimPoint } from "./camera-direction.js";
import { simplifyStroke } from "./camera-follow.js";
import { objectPointAt } from "./object-travel.js";

const JUMP = 0.75, JUMP_RATIO = 6; // metres between two samples, and how many times its neighbours

/** Set down somewhere else, as at a cut, is no way: the line ends there and another begins. */
function strokesOf(points) {
	const steps = points.slice(1).map((point, i) => Math.hypot(point.x - points[i].x, point.z - points[i].z));
	const strokes = [[]];
	points.forEach((point, i) => {
		const step = steps[i - 1] ?? 0, beside = Math.max(steps[i - 2] ?? 0, steps[i] ?? 0);
		if (step > JUMP && step > JUMP_RATIO * beside) strokes.push([]);
		const stroke = strokes.at(-1), last = stroke.at(-1);
		if (!last || Math.hypot(point.x - last.x, point.z - last.z) > 0.01) stroke.push(point);
	});
	return strokes.filter((stroke) => stroke.length > 1).map((stroke) => simplifyStroke(stroke, 0.02));
}

function hiddenWithParents(objects, object) {
	const seen = new Set();
	for (let at = object; at && !seen.has(at.id); at = objects.get(at.parent)) {
		if (at.hidden) return true;
		seen.add(at.id);
	}
	return false;
}

/** `travel`: where the code takes them, by the id of the module's own object (code-travel.js); null while it is not known. */
export function objectWays(records, travel) {
	const objects = new Map(records.map((record) => [record.id, record])), ways = [];
	for (const object of records) {
		if (object.attach || hiddenWithParents(objects, object)) continue;
		if (object.path?.points?.length > 1) ways.push({ id: object.id, path: object.path });
		else {
			const way = travel?.get(object.sourceRoot ?? object.id);
			if (way) ways.push({ id: object.id, strokes: strokesOf(way.map(({ frame, x, y, z }) => objectPointAt(objects, object, [x, y, z], frame))) });
		}
	}
	return ways;
}

const EVERY = 2, REACH = 0.3; // frames; and metres: less than this is swaying on the spot

/** Where the takes of the cast lead them. */
export function castWays(cast) {
	return (cast?.characters ?? []).filter((entry) => !entry.hidden).flatMap(({ id }) => {
		const points = Array.from({ length: Math.ceil(cast.frameCount / EVERY) }, (_, i) => castAimPoint(id, i * EVERY, cast)).filter(Boolean);
		return points.some((point) => Math.hypot(point.x - points[0].x, point.z - points[0].z) > REACH) ? [{ id: `character:${id}`, strokes: strokesOf(points) }] : [];
	});
}
