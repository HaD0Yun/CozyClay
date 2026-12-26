// A pencil stroke becomes a line in space that goes round the things under it.
import assert from "node:assert/strict";
import { BoxGeometry, CylinderGeometry, Group, Matrix4, Mesh, MeshBasicMaterial, PerspectiveCamera, PlaneGeometry, Raycaster, Scene, SphereGeometry, Vector2, Vector3 } from "three";
import { guideShapes } from "../src/scene-node/stroke/guide-shapes.js";
import { calmed } from "../src/scene-node/stroke/live-stroke.js";
import { strokeField } from "../src/scene-node/stroke/stroke-field.js";
import { ropeOf } from "../src/scene-node/stroke/stroke-shape.js";
import { evenLine, strokeCurve } from "../src/scene-node/stroke/stroke-curve.js";
import { anchorOf, carried, standing } from "../src/scene-node/stroke/stroke-anchor.js";
import { cleanStrokes } from "../src/pencil-strokes.js";

const W = 1000, H = 800, paint = new MeshBasicMaterial();
function stage(parts, eye = [0, 1, 10], at = [0, 1, 0]) {
	const scene = new Scene(), camera = new PerspectiveCamera(40, W / H, 0.1, 500);
	for (const [geometry, x, y, z] of parts) scene.add(new Mesh(geometry, paint)).children.at(-1).position.set(x, y, z);
	camera.position.set(...eye);
	camera.lookAt(...at);
	camera.updateMatrixWorld();
	const field = strokeField(guideShapes(scene, camera.position)), caster = new Raycaster(), ndc = new Vector2();
	const rayAt = ({ x, y }) => {
		caster.setFromCamera(ndc.set(x / W * 2 - 1, 1 - y / H * 2), camera);
		return { origin: caster.ray.origin.clone(), dir: caster.ray.direction.clone() };
	};
	const pixel = (x, y, z = 0) => { const p = new Vector3(x, y, z).project(camera); return { x: (p.x + 1) / 2 * W, y: (1 - p.y) / 2 * H }; };
	return { scene, camera, field, rayAt, pixel };
}
/** Straight strokes through these pixels, at 8 px steps. */
function through(...corners) {
	const out = [corners[0]];
	for (let i = 1; i < corners.length; i++) {
		const [a, b] = [corners[i - 1], corners[i]], n = Math.max(1, Math.round(Math.hypot(b.x - a.x, b.y - a.y) / 8));
		for (let k = 1; k <= n; k++) out.push({ x: a.x + (b.x - a.x) * k / n, y: a.y + (b.y - a.y) * k / n });
	}
	return out;
}
const pillar = new CylinderGeometry(0.5, 0.5, 6, 48);
const biggestLeap = (points) => { const d = points.slice(1).map((p, i) => p.distanceTo(points[i])).sort((a, b) => a - b); return d.at(-1) / d[d.length >> 1]; };
const ground = [new PlaneGeometry(100, 100).rotateX(-Math.PI / 2), 0, 0, 0];

// What leads and what is only a wall.
{
	const { field } = stage([[pillar, 0, 3, 0], ground]);
	assert.equal(field.hits({ origin: new Vector3(3, 5, 5), dir: new Vector3(0, -1, 0) }).length, 0, "the floor leads nothing");
	assert.ok(Math.abs(field.end({ origin: new Vector3(3, 5, 5), dir: new Vector3(0, -1, 0) }) - 5) < 0.02, "but a line ends there");
	assert.equal(field.hits({ origin: new Vector3(0, 3, 5), dir: new Vector3(0, 0, -1) }).length, 2, "in and out of the pillar");
	assert.ok(Math.abs(field.closest({ origin: new Vector3(1.5, 3, 5), dir: new Vector3(0, 0, -1) }, Infinity) - 1) < 0.02);
}
// A zigzag down a pillar winds round it: every other crossing is behind.
{
	const { field, rayAt, pixel } = stage([[pillar, 0, 3, 0], ground]);
	const turns = [[-0.9, 2.4], [0.9, 2.1], [-0.9, 1.8], [0.9, 1.5], [-0.9, 1.2], [0.9, 0.9]].map(([x, y]) => pixel(x, y));
	const strokes = through(...turns), curve = strokeCurve(field, strokes, rayAt), { points } = curve.line();
	assert.equal(curve.stops.length, 5);
	const sides = [2.25, 1.95, 1.65, 1.35, 1.05].map((y) => Math.sign(points.reduce((best, p) => Math.hypot(p.x, (p.y - y) * 2) < Math.hypot(best.x, (best.y - y) * 2) ? p : best).z));
	assert.deepEqual(sides, [1, -1, 1, -1, 1], "front, behind, front, ...");
	assert.ok(points.every((p) => Math.hypot(p.x, p.z) > 0.5), "never through the pillar");
	assert.ok(biggestLeap(points) < 12, "no leaps: " + biggestLeap(points));
	points.forEach((p, i) => { const at = pixel(p.x, p.y, p.z); assert.ok(Math.hypot(at.x - strokes[i].x, at.y - strokes[i].y) < 0.01, "in the picture it is where it was drawn"); });
	// Turned over by hand: only that crossing goes to the other side.
	const second = curve.stops[1], front = curve.line(new Map([[second.run.start, 0]]));
	const middle = (second.run.start + second.run.end) >> 1;
	assert.ok(points[middle].z < 0 && front.points[middle].z > 0, "a pick brings the second crossing to the front");
	console.log("PASS a zigzag winds round a pillar, and a crossing can be turned over");
}
// The wider the hand goes round, the farther the line stays.
{
	const { field, rayAt, pixel } = stage([[pillar, 0, 3, 0], ground]);
	const nearest = (reach) => {
		const { points } = strokeCurve(field, through(...[[-reach, 2], [reach, 1.8], [-reach, 1.6], [reach, 1.4]].map(([x, y]) => pixel(x, y))), rayAt).line();
		return Math.max(...points.map((p) => Math.abs(p.z)));
	};
	assert.ok(nearest(1.5) > nearest(0.7) + 0.3, `${nearest(0.7)} ${nearest(1.5)}`);
	console.log("PASS how wide the hand goes round is how far the line stays");
}
// A ring over a ball closes behind it.
{
	const { field, rayAt, pixel } = stage([[new SphereGeometry(1, 48, 32), 0, 1.2, 0], ground]);
	const ring = Array.from({ length: 49 }, (_, i) => { const a = i / 48 * 2 * Math.PI; return pixel(Math.sin(a) * 1.4, 1.2 - Math.cos(a) * 0.3); });
	const curve = strokeCurve(field, through(...ring), rayAt), { points, closed } = curve.line();
	assert.ok(closed);
	assert.ok(Math.min(...points.map((p) => p.z)) < -1 && Math.max(...points.map((p) => p.z)) > 1, "in front below, behind above");
	assert.ok(points[0].distanceTo(points.at(-1)) < 0.2, "and it closes: " + points[0].distanceTo(points.at(-1)));
	assert.ok(points.every((p) => p.distanceTo(new Vector3(0, 1.2, 0)) > 1));
	console.log("PASS a ring goes round a ball");
}
// Past a row of boxes the line lies on what is seen of each, and nothing makes it go behind one.
{
	const box = new BoxGeometry(1, 3, 1), { field, rayAt, pixel } = stage([[box, -2.5, 1.5, 0], [box, 0, 1.5, 0], [box, 2.5, 1.5, 0], ground], [0, 1.5, 14], [0, 1.5, 0]);
	const { points } = strokeCurve(field, through(pixel(-4, 1.5, 0.6), pixel(4, 1.5, 0.6)), rayAt).line();
	const depth = points.map((p) => p.z);
	assert.ok(Math.min(...depth) > -0.4 && Math.max(...depth) < 0.6, `on their fronts and sides: ${Math.min(...depth)} ${Math.max(...depth)}`);
	for (const x of [-2.5, 0, 2.5]) assert.ok(Math.abs(points.reduce((best, p) => Math.abs(p.x - x) < Math.abs(best.x - x) ? p : best).z - 0.52) < 0.05, "on the front of the one at " + x);
	console.log("PASS a straight stroke passes a row of boxes");
}
// One box half behind another: no step in depth.
{
	const { field, rayAt, pixel } = stage([[new BoxGeometry(3, 1, 1), 0, 0.5, 1], [new BoxGeometry(2, 2, 1), 0, 1, -3], ground], [0, 2.5, 10], [0, 1, 0]);
	const curve = strokeCurve(field, through(pixel(-0.6, 0.2, 1.5), pixel(-0.2, 2.4, -3), pixel(0.2, 2.4, -3), pixel(0.6, 0.2, 1.5)), rayAt), { points } = curve.line();
	assert.ok(biggestLeap(points) < 14, "no step: " + biggestLeap(points));
	console.log("PASS over one box and the one behind it without a step");
}
// Nothing to go by, and a thing that is told to be missed.
{
	const { field, rayAt, pixel } = stage([[pillar, 0, 3, 0], ground]);
	assert.equal(strokeCurve(field, through(pixel(2, 0.5), pixel(3, 1)), rayAt), null);
}
// The parts of one thing, a mirrored one and a room.
{
	const scene = new Scene(), car = new Group(), eye = new Vector3(0, 2, 12);
	car.name = "Car";
	for (const z of [-4, 0, 4]) car.add(new Mesh(new BoxGeometry(2, 1, 3.9), paint)).children.at(-1).position.set(0, 1, z);
	car.scale.x = -1;
	const room = new Mesh(new BoxGeometry(30, 10, 30), paint);
	scene.add(car, room);
	const field = strokeField(guideShapes(scene, eye)), hits = field.hits({ origin: eye.clone().setY(5).setZ(0), dir: new Vector3(0, -1, 0) });
	assert.deepEqual(hits.map(({ enters }) => enters), [true, false], "a mirrored thing keeps its outside, and the room is a wall");
	console.log("PASS things, walls and mirrored parts");
}
// From the ground over a box and down behind it: it touches the ground, the front and the top, and does not hang in the air.
// Drawn round the box it is a level hoop, and wound down to the ground it never runs through the box.
{
	const { field, rayAt, pixel } = stage([[new BoxGeometry(1, 1, 1), 0, 0.5, 0], ground], [2, 3, 6], [0, 0.5, 0]);
	const box = (p) => Math.hypot(Math.max(0, Math.abs(p.x) - 0.5), Math.max(0, Math.abs(p.y - 0.5) - 0.5), Math.max(0, Math.abs(p.z) - 0.5));
	const inside = (p) => Math.abs(p.x) < 0.49 && Math.abs(p.y - 0.5) < 0.49 && Math.abs(p.z) < 0.49;
	const over = strokeCurve(field, through(pixel(0, 0, 1.8), pixel(0, 0, 0.5), pixel(0, 1, 0.5), pixel(0, 1, -0.5), pixel(0, 0, -4)), rayAt).line().points;
	const hanging = over.filter((p) => Math.min(p.y, box(p)) > 0.1);
	assert.ok(hanging.length < over.length * 0.2 && hanging.every(({ z }) => z < 0), "only where it comes down behind the box: " + hanging.length + " of " + over.length);
	assert.ok(over[0].y < 0.05 && over.at(-1).y < 0.05, "both ends lie on the ground");
	const ring = through(...Array.from({ length: 41 }, (_, i) => pixel(Math.cos(i / 40 * 2 * Math.PI) * 1.2, 0.5, Math.sin(i / 40 * 2 * Math.PI) * 1.2)));
	const hoop = strokeCurve(field, ring, rayAt).line().points;
	assert.ok(hoop.every((p) => Math.abs(p.y - 0.5) < 0.08 && Math.abs(Math.hypot(p.x, p.z) - 1.2) < 0.15), "level, as wide as it was drawn");
	const down = strokeCurve(field, through(...[[-1, 1], [1, 0.8], [-1, 0.5], [1, 0.3], [-1, 0.1]].map(([x, y]) => pixel(x, y))), rayAt).line().points;
	assert.ok(!down.some(inside), "not through the box");
	console.log("PASS from the ground over a box, a hoop round it, and a line wound down to the ground");
}
// Over the edges of a box the line goes round them: no part of it runs through the box, also between its points. It bends
// where the hand did and not where the hand trembled.
{
	const { field, rayAt, pixel } = stage([[new BoxGeometry(1, 1, 1), 0, 0.5, 0], ground], [2, 3, 6], [0, 0.5, 0]);
	const strokes = { over: [[0.1, 0.1, 0.5], [0.05, 1, 0.5], [-0.1, 1, -0.5], [-0.1, 0, -4]], slip: [[0.1, 0.5, 0.5], [0.05, 1, 0.5], [-0.1, 1, -0.5], [-0.2, 0, -3]], round: [[-0.4, 0.6, 0.5], [0.5, 0.4, 0.5], [0.5, 0.7, -0.4]], corner: [[0.2, 0.7, 0.5], [0.45, 1, 0.45], [0.5, 0.6, 0.2]] };
	for (const [name, places] of Object.entries(strokes)) {
		const { path, points } = strokeCurve(field, through(...places.map((at) => pixel(...at))), rayAt).line(), stored = evenLine(path, false);
		assert.ok(path.length >= points.length);
		const drawn = through(...places.map((at) => pixel(...at))), shown = ropeOf(stored.map((p) => p.toArray())).points.map((p) => pixel(...p.toArray()));
		const aside = Math.max(...shown.map((p) => Math.min(...drawn.map((q) => Math.hypot(p.x - q.x, p.y - q.y)))));
		assert.ok(aside < 5, name + " stays where it was drawn: " + aside); // 8 px from one to the next
		for (const line of [path, stored]) assert.ok(line.slice(1).every((p, i) => field.clear(line[i], p)), name + " goes round the edges");
	}
	const hand = Array.from({ length: 60 }, (_, i) => ({ x: i * 8, y: 100 * Math.sin(i / 12) + (i % 2 ? 2 : -2) })), calm = calmed(hand);
	assert.deepEqual([calm[0], calm.at(-1)], [hand[0], hand.at(-1)]);
	assert.ok(calm.slice(4, -4).every(({ x, y }) => Math.abs(y - 100 * Math.sin(x / 96)) < 1.5), "the trembling is gone, the bend is there");
	const { points: tapered, widths } = ropeOf([[0, 0, 0], [4, 0, 0]]), half = widths.length >> 1;
	assert.ok(tapered.length === widths.length && widths[0] < 0.3 && widths.at(-1) < 0.3 && widths[half] === 1, "thin at both ends, full between them, also with two points");
	assert.ok(widths.slice(1, half).every((width, i) => width >= widths[i]), "it only widens towards the middle");
	assert.ok(ropeOf([[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 0]]).widths.every((width) => width === 1), "a ring has no ends");
	const cached = ropeOf([[0, 0, 0], [4, 0, 0]]), updated = ropeOf([[0, 0, 0], [4, 1, 0]], cached);
	assert.equal(updated.points.length, cached.points.length, "a live rope keeps its sample count when the stroke grows by the same segment");
	assert.equal(updated.points[0], cached.points[0], "a live rope reuses its point vectors");
	assert.equal(updated.widths, cached.widths, "a live rope reuses its width array");
	assert.equal(updated.widthPairs, cached.widthPairs, "a live rope reuses its width buffer");
	console.log("PASS round the edges of a box, a calm hand, and a tip at each end");
}
// A thing with steps in it, as a car has from its roof to its bonnet: what is drawn on it lies on what is seen of it, from
// every side, and goes where the thing goes.
{
	const paths = { over: [[0, 1.34, -1], [0, 1.34, 0.6], [0, 0.88, 0.9], [0, 0.88, 1.9]], roof: [[-0.6, 1.34, 0.4], [0.6, 1.34, 0.2], [-0.6, 1.34, -0.4]], wheel: [[0.94, 0.5, 1.1], [0.94, 0.3, 1.4], [0.94, 0.2, 1.2]] };
	for (const [eye, drawn] of [[[3.6, 3.2, 4.8], ["over", "roof", "wheel"]], [[1.5, 6, 2], ["over", "roof"]], [[-3, 5, 3], ["over", "roof"]]]) {
		const { scene, camera, rayAt, pixel } = stage([ground], eye, [0, 0.7, 0]), holder = new Group(), car = new Group(), wheel = new Group();
		holder.userData.sceneObjectId = "three-id:car";
		car.name = "Car";
		for (const [y, z, w, h, l] of [[0.62, 0, 1.7, 0.5, 4], [1.05, -0.25, 1.42, 0.42, 2], [1.29, -0.25, 1.46, 0.08, 1.8]]) car.add(new Mesh(new BoxGeometry(w, h, l), paint)).children.at(-1).position.set(0, y, z);
		wheel.position.set(0.8, 0.36, 1.25);
		scene.add(holder.add(car.add(wheel.add(new Mesh(new CylinderGeometry(0.36, 0.36, 0.26, 32).rotateZ(Math.PI / 2), paint)))));
		const field = strokeField(guideShapes(scene, camera.position));
		for (const name of drawn) {
			const pixels = through(...paths[name].map((at) => pixel(...at))), curve = strokeCurve(field, pixels, rayAt), { points, closed } = curve.line();
			const off = Math.max(...points.map((p) => field.distance(p)));
			assert.ok(off < 0.08, `${name} from ${eye} lies on the car: ${off}`);
			const behind = Math.max(...points.map((p, i) => p.distanceTo(camera.position) - field.hits(rayAt(pixels[i]))[0].t));
			assert.ok(behind < 0.15, `${name} from ${eye} is on what is seen of it: ${behind}`);
			const on = anchorOf(field, curve, points, closed);
			assert.equal(on.at[0], "three-id:car");
			assert.equal(on.at.length > 2, name !== "over", "on one part of it, or on the whole of it");
			const [stroke] = cleanStrokes([{ id: "s", color: "#fff", points: points.map((p) => p.toArray()), on }]);
			holder.position.set(3, 0, 1);
			holder.rotation.y = 0.5;
			wheel.rotation.x = 1;
			scene.updateMatrixWorld(true);
			const now = strokeField(guideShapes(scene, camera.position)), [there] = standing(scene, [stroke]);
			assert.ok(Math.max(...there.points.map((p) => now.distance(new Vector3(...p)))) < 0.08, name + " is still on the car when it has driven on");
			assert.deepEqual(there.points[0], carried(there.moved, stroke.points[0]));
			scene.remove(holder);
			assert.deepEqual(standing(scene, [stroke])[0].points, stroke.points, "without the car it is where it was drawn");
			scene.add(holder);
			holder.position.set(0, 0, 0);
			holder.rotation.y = wheel.rotation.x = 0;
			scene.updateMatrixWorld(true);
		}
		// A stroke that only starts at the car points somewhere: it belongs to the scene.
		const away = through(pixel(0.86, 0.6, 1.6), pixel(6, 0, 4)), curve = strokeCurve(field, away, rayAt), line = curve?.line();
		if (line) assert.equal(anchorOf(field, curve, line.points, line.closed), null);
	}
	assert.equal(cleanStrokes([{ id: "s", color: "#fff", points: [[0, 0, 0], [1, 0, 0]], on: { at: ["x"], rest: [1] } }])[0].on, undefined);
	assert.deepEqual(carried(new Matrix4().makeTranslation(1, 2, 3), [1, 1, 1]), [2, 3, 4]);
	console.log("PASS a stroke lies on a thing with steps in it and goes with it");
}
{
	const { points } = { points: [new Vector3(), new Vector3(1, 0, 0), new Vector3(1, 1, 0)] }, even = evenLine(points, true, 30);
	assert.ok(even.length <= 34 && even.at(-1).distanceTo(points[0]) < 0.12);
}
console.log("PASS strokes in space");
