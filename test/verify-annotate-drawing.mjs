// The Annotate pen's drawing (annotate-drawing.js through annotate-hits.js and
// context-chip-actions.js): a stroke drawn on the floor, on an upright face of
// the set or on an object reaches the mark with the surface it lies on, its
// anchor and its size in metres on that surface, a closed one's area and an
// outline of at most 32 points, through tilted perspective and orthographic
// views, near and far. What the mark points at (hit, members, points, screen,
// length) is unchanged: its hash is the one the code before drawings gave.
// Synthetic strokes: known world shapes projected to the screen and read back
// sample by sample, the way the stage reads the pointer.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import * as THREE from "three";
import { createFloorRaycastTools } from "../src/floor-raycast.js";
import { createAnnotateHits } from "../src/annotate-hits.js";
import { registerAnnotateWorld } from "../src/viewport-sketch.js";
import { createMark } from "../src/context-chip-actions.js";
import { consumeMarks, marksForAgent } from "../src/context-chips.js";
import { OUTLINE_MAX, readDrawing } from "../src/annotate-drawing.js";

const W = 1438, H = 800, TOL = 0.03; // metres: a sample every 4 px and centimetre rounding
const canvas = { getBoundingClientRect: () => ({ left: 0, top: 0, width: W, height: H }) };
const scene = new THREE.Scene();
const wall = new THREE.Mesh(new THREE.BoxGeometry(12, 4, 0.2), new THREE.MeshBasicMaterial());
wall.position.set(0, 2, -5); wall.name = "BackWall"; scene.add(wall); // its front face is the plane z = -4.9
const crate = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial());
crate.position.set(3, 0.5, -1); crate.userData.sceneObjectId = "obj-crate"; scene.add(crate);
scene.updateMatrixWorld(true);
registerAnnotateWorld(() => ({ characters: [], objects: [{ id: "obj-crate", name: "Crate" }], rigs: {}, timeline: { currentFrame: 0 } }));

const perspective = (position, target, fov = 50) => { const c = new THREE.PerspectiveCamera(fov, W / H, 0.05, 200); c.position.set(...position); c.lookAt(...target); c.updateMatrixWorld(); return c; };
const orthographic = (position, target, half = 6) => { const c = new THREE.OrthographicCamera(-half * W / H, half * W / H, half, -half, 0.05, 200); c.position.set(...position); c.lookAt(...target); c.updateMatrixWorld(); return c; };
const VIEWS = {
	tilted: perspective([4, 5, 6], [0, 0.5, -2]),
	low: perspective([-3, 1.6, 4], [0.5, 1, -3]),
	near: perspective([1, 2.2, 1], [1, 0, -2], 60),
	far: perspective([0, 18, 24], [0, 0, -2], 30),
	ortho: orthographic([6, 8, 8], [0, 0.5, -2]),
	top: orthographic([0.01, 20, 0], [0, 0, 0], 7),
};

/** The screen path of a world polyline, densified the way pointermove samples it (one sample per ~4 px). */
function draw(view, world) {
	let camera = VIEWS[view];
	const tools = createAnnotateHits({ canvas, scene, camera: () => camera, ours: () => false, floorTools: createFloorRaycastTools() });
	const toScreen = (p) => { const v = new THREE.Vector3(p.x, p.y, p.z).project(camera); return { x: ((v.x + 1) / 2) * W, y: ((1 - v.y) / 2) * H }; };
	const corners = world.map(toScreen), screen = [corners[0]];
	for (let i = 1; i < corners.length; i += 1) {
		const a = corners[i - 1], b = corners[i], steps = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 4));
		for (let t = 1; t <= steps; t += 1) screen.push({ x: a.x + (b.x - a.x) * t / steps, y: a.y + (b.y - a.y) * t / steps });
	}
	const done = { screen: [], hits: [], points: [], floor: [] };
	for (const s of screen) {
		const at = tools.hitAt(s.x, s.y), floor = tools.floorAt(s.x, s.y);
		if (!at) continue;
		done.screen.push(s); done.hits.push(at); done.points.push(at.point);
		if (floor) done.floor.push(floor);
	}
	camera = VIEWS[view];
	return tools.readPen(done);
}

const rect = (cx, cz, w, d, y = 0) => [[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]].map(([a, b]) => ({ x: cx + a * w / 2, y, z: cz + b * d / 2 }));
const wallRect = (cx, cy, w, h, z = -4.9) => [[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]].map(([a, b]) => ({ x: cx + a * w / 2, y: cy + b * h / 2, z }));
const circle = (cx, cz, r, n = 96) => Array.from({ length: n + 1 }, (_, i) => ({ x: cx + Math.cos(i / n * Math.PI * 2) * r, y: 0, z: cz + Math.sin(i / n * Math.PI * 2) * r }));
const line = (a, b) => [a, b];

const CASES = [
	{ name: "a 2 x 1 m rectangle on the floor, tilted view", view: "tilted", world: rect(1, -2, 2, 1), surface: "floor", closed: true, anchor: { x: 1, y: 0, z: -2 }, extent: { x: 2, z: 1 }, area: 2 },
	{ name: "the same rectangle, orthographic", view: "ortho", world: rect(1, -2, 2, 1), surface: "floor", closed: true, anchor: { x: 1, y: 0, z: -2 }, extent: { x: 2, z: 1 }, area: 2 },
	{ name: "the same rectangle, near", view: "near", world: rect(1, -2, 2, 1), surface: "floor", closed: true, anchor: { x: 1, y: 0, z: -2 }, extent: { x: 2, z: 1 }, area: 2 },
	{ name: "a 4 x 3 m rectangle on the floor, far", view: "far", world: rect(-2, 1, 4, 3), surface: "floor", closed: true, anchor: { x: -2, y: 0, z: 1 }, extent: { x: 4, z: 3 }, area: 12 },
	{ name: "a 0.8 x 2 m tall shape on the wall's face, low view", view: "low", world: wallRect(0, 1.3, 0.8, 2), surface: "environment", closed: true, anchor: { x: 0, y: 1.3, z: -4.9 }, extent: { across: 0.8, up: 2 }, area: 1.6 },
	{ name: "the tall shape on the wall, orthographic", view: "ortho", world: wallRect(-1, 1.5, 1, 2.4), surface: "environment", closed: true, anchor: { x: -1, y: 1.5, z: -4.9 }, extent: { across: 1, up: 2.4 }, area: 2.4 },
	{ name: "a 0.75 m circle on the floor, from the top", view: "top", world: circle(-1, 2, 0.75), surface: "floor", closed: true, anchor: { x: -1, y: 0, z: 2 }, extent: { x: 1.5, z: 1.5 }, area: Math.PI * 0.75 ** 2 },
	{ name: "a 3 m open line on the floor", view: "tilted", world: line({ x: -2, y: 0, z: -1 }, { x: 1, y: 0, z: -1 }), surface: "floor", closed: false, anchor: { x: -0.5, y: 0, z: -1 }, extent: { x: 3, z: 0 } },
	{ name: "a line across the crate's front face", view: "tilted", world: line({ x: 2.7, y: 0.3, z: -0.5 }, { x: 3.3, y: 0.7, z: -0.5 }), surface: "object", closed: false, anchor: { x: 3, y: 0.5, z: -0.5 }, extent: { across: 0.6, up: 0.4 } },
];

const results = CASES.map((entry) => ({ entry, read: draw(entry.view, entry.world) }));
// What a mark points at, as the code before drawings read it for the same strokes.
const pointing = results.map(({ read }) => { const { drawing: _drawing, ...rest } = read; return rest; });
const digest = createHash("sha256").update(JSON.stringify(pointing, (_, v) => (typeof v === "number" ? Math.round(v * 1e6) / 1e6 : v))).digest("hex").slice(0, 16);
console.log(`pointing hash ${digest}`);
assert.equal(digest, "9b19692a3717fe65", "what the marks point at is unchanged");

const near = (a, b, what) => assert.ok(Math.abs(a - b) <= TOL, `${what}: ${a} against ${b}`);
for (const { entry, read } of results) {
	const d = read.drawing;
	assert.ok(d, `${entry.name}: a drawing`);
	assert.equal(d.surface.type, entry.surface, `${entry.name}: drawn on the ${entry.surface}`);
	assert.equal(d.closed, entry.closed, `${entry.name}: closed`);
	for (const axis of "xyz") near(d.anchor[axis], entry.anchor[axis], `${entry.name}: anchor ${axis}`);
	assert.deepEqual(Object.keys(d.extent_m), Object.keys(entry.extent), `${entry.name}: the surface's axes`);
	for (const [axis, size] of Object.entries(entry.extent)) near(d.extent_m[axis], size, `${entry.name}: extent ${axis}`);
	if (entry.area) assert.ok(Math.abs(d.area_m2 - entry.area) <= TOL * 4 + entry.area * 0.02, `${entry.name}: area ${d.area_m2} against ${entry.area}`);
	else assert.equal(d.area_m2, undefined, `${entry.name}: an open stroke has no area`);
	assert.ok(d.outline.length >= 2 && d.outline.length <= OUTLINE_MAX, `${entry.name}: ${d.outline.length} outline points`);
	// The outline lies on the surface it was drawn on.
	for (const p of d.outline) {
		if (entry.surface === "floor") assert.equal(p.y, 0, `${entry.name}: outline on the floor`);
		if (entry.surface === "environment") near(p.z, -4.9, `${entry.name}: outline on the wall's face`);
	}
	if (entry.extent.up) assert.deepEqual(d.axes.up, [0, 1, 0], `${entry.name}: up is +Y`);
}
// A wall rectangle's outline keeps its four corners.
const tall = results[4].read.drawing.outline;
for (const corner of wallRect(0, 1.3, 0.8, 2).slice(0, 4)) assert.ok(tall.some((p) => Math.hypot(p.x - corner.x, p.y - corner.y, p.z - corner.z) <= TOL * 2), `the wall shape keeps its corner ${JSON.stringify(corner)}`);
// A 600-sample circle still carries at most 32 points.
const dense = draw("top", circle(0, 0, 3, 600)).drawing;
assert.ok(dense.outline.length <= OUTLINE_MAX && dense.outline.length >= 8, `${dense.outline.length} outline points`);

// Two strokes before Send stay two marks, in order, each with its own drawing.
consumeMarks();
createMark("pen", draw("tilted", rect(1, -2, 2, 1)));
createMark("pen", draw("low", wallRect(0, 1.3, 0.8, 2)));
const sent = marksForAgent().marks;
assert.equal(sent.length, 2);
assert.deepEqual(sent.map((mark) => [mark.n, mark.drawing.surface.type]), [[1, "floor"], [2, "environment"]]);
assert.match(sent[0].about, /drawing/);
consumeMarks();

// A rectangle drawn on a top face tilted 22 degrees: the outline stays on the face and the extent is its own size.
const tiltN = new THREE.Vector3(0.4, 1, 0).normalize(), tiltU = new THREE.Vector3(1, 0, 0).addScaledVector(tiltN, -tiltN.x).normalize();
const tiltO = new THREE.Vector3(0.5, 1, 0.2), tiltV = new THREE.Vector3(0, 0, 1);
const tilted = readDrawing([[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]].map(([a, b]) => ({
	point: tiltO.clone().addScaledVector(tiltU, a * 0.5).addScaledVector(tiltV, b * 0.25), normal: tiltN, hit: { type: "prop", id: "ramp", face: "top" },
})), { closed: true });
for (const p of tilted.outline) near(new THREE.Vector3(p.x, p.y, p.z).sub(tiltO).dot(tiltN), 0, "tilted outline off its face");
near(tilted.extent_m.x, 1, "tilted extent along x"); near(tilted.extent_m.z, 0.5, "tilted extent along z");
console.log(`ok annotate drawing: ${CASES.length} strokes in ${Object.keys(VIEWS).length} views, outline <= ${OUTLINE_MAX}`);
