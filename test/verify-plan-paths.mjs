// The Top-View shows every way that something takes: drawn routes, and where the scene's code leads objects.
import { sameFootprint } from "../src/plan-view.js";
import assert from "node:assert/strict";
import * as THREE from "three";
import { objectWays } from "../src/plan-paths.js";
import { createSource } from "../src/scene-node/source.js";

const FRAMES = 96;
let calls = 0;
const source = createSource(() => {
	const scene = new THREE.Scene();
	const add = (name, x) => {
		const root = new THREE.Group();
		root.name = name;
		root.position.set(x, 0, 0);
		root.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial()));
		scene.add(root);
		return root;
	};
	const car = add("Car", 0), lamp = add("Lamp", 5), man = add("Man", -5);
	return { scene, frames: FRAMES, fps: 24, camera: new THREE.PerspectiveCamera(), frame(f) {
		calls++;
		car.position.set(Math.sin(f / 30) * 4, 0, f * 0.05);
		lamp.position.x = 5 + Math.sin(f) * 0.05; // it only sways
		man.position.set(f < 48 ? -5 : 9, 0, f * 0.04); // set down somewhere else at a cut
	} };
});
const rows = source.createDocument().scenes[0].objects, row = (name) => rows.find((entry) => entry.name === name);
source.seek(20);
let travel;
for (let i = 0; !(travel = source.codeTravel(0)); i++) assert.ok(i < FRAMES, "it ends");
const shown = row("Car");
assert.deepEqual([...travel.keys()].sort(), [row("Car").id, row("Man").id].sort(), "what stands or sways has no way");
const seen = calls;
source.seek(20);
assert.equal(calls, seen, "the frame on screen is back");
assert.equal(source.codeTravel(5), travel, "the film runs once");
console.log("PASS the film tells where the code takes each object");

const way = (records, id) => objectWays(records, travel).find((entry) => entry.id === id);
const [stroke] = way(rows, shown.id).strokes;
assert.ok(Math.hypot(stroke.at(-1).x - Math.sin(95 / 30) * 4, stroke.at(-1).z - 95 * 0.05) < 1e-6, "it ends where the car ends");
assert.equal(way(rows, row("Man").id).strokes.length, 2, "a cut breaks the line");
// Moved and turned in the editor, the way goes with it.
const turned = { ...shown, x: 10, rot: 90 }, [line] = way(rows.map((entry) => entry === shown ? turned : entry), shown.id).strokes;
assert.ok(Math.hypot(line.at(-1).x - (10 + 95 * 0.05), line.at(-1).z + Math.sin(95 / 30) * 4) < 1e-6);
const path = { points: [{ x: 0, y: 0, z: 0 }, { x: 4, y: 0, z: 0 }] };
assert.deepEqual(way(rows.map((entry) => entry === shown ? { ...shown, path } : entry), shown.id), { id: shown.id, path }, "its own route is the only way it goes");
assert.ok(way([...rows, { ...shown, id: "copy", sourceRoot: shown.id, x: 20 }], "copy").strokes[0].at(-1).x > 19, "a copy goes beside it");
for (const gone of [{ hidden: true }, { attach: { characterId: "a" } }]) assert.equal(way(rows.map((entry) => entry === shown ? { ...shown, ...gone } : entry), shown.id), undefined);
assert.deepEqual(objectWays(rows, null), [], "nothing before the film has been run through");
const mark = { x: 1, z: 2, yaw: 0, lies: 0, footprint: { width: 1, depth: 2 } };
assert.ok(sameFootprint(mark, structuredClone(mark)), "a picked thing that stands still keeps its mark");
assert.ok(!sameFootprint(mark, { ...mark, x: 1.5 }) && !sameFootprint(mark, { ...mark, footprint: { width: 1, depth: 3 } }), "one that moves or grows takes it along");
console.log("PASS routes, moved objects, copies and cuts on the map");
