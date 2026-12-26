// A pencil stroke becomes a line in space that goes round the things under it.
import assert from "node:assert/strict";
import { BoxGeometry, CylinderGeometry, Group, Mesh, MeshBasicMaterial, PerspectiveCamera, PlaneGeometry, Raycaster, Scene, SphereGeometry, Vector2, Vector3 } from "three";
import { guideShapes } from "../src/scene-node/stroke/guide-shapes.js";
import { strokeField } from "../src/scene-node/stroke/stroke-field.js";
import { evenLine, strokeCurve } from "../src/scene-node/stroke/stroke-curve.js";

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
// Past a row of boxes the line stays straight: nothing makes it turn.
{
	const box = new BoxGeometry(1, 3, 1), { field, rayAt, pixel } = stage([[box, -2.5, 1.5, 0], [box, 0, 1.5, 0], [box, 2.5, 1.5, 0], ground], [0, 1.5, 14], [0, 1.5, 0]);
	const { points } = strokeCurve(field, through(pixel(-4, 1.5, 0.6), pixel(4, 1.5, 0.6)), rayAt).line();
	const depth = points.map((p) => p.z);
	assert.ok(Math.min(...depth) > 0.3, "in front of all of them: " + Math.min(...depth));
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
{
	const { points } = { points: [new Vector3(), new Vector3(1, 0, 0), new Vector3(1, 1, 0)] }, even = evenLine(points, true, 30);
	assert.ok(even.length <= 34 && even.at(-1).distanceTo(points[0]) < 0.12);
}
console.log("PASS strokes in space");
