// A path drawn for an object that the scene's code moves is the only thing that moves it over the floor.
import assert from "node:assert/strict";
import * as THREE from "three";
import { objectTransformAt } from "../src/object-path.js";
import { objectPointAt, sceneObjectTravelMatrixAt } from "../src/object-travel.js";
import { createSource } from "../src/scene-node/source.js";
import { withMiddles } from "../src/scene-node/followed-objects.js";

const FRAMES = 48;
const source = createSource(() => {
	const scene = new THREE.Scene();
	const add = (name, x) => {
		const root = new THREE.Group();
		root.name = name;
		root.position.set(x, 0, -3);
		root.add(new THREE.Mesh(new THREE.BoxGeometry(1, 1, 2), new THREE.MeshBasicMaterial()));
		root.children[0].position.y = 0.5;
		scene.add(root);
		return root;
	};
	const car = add("Car", -6), post = add("Post", 4);
	return { scene, frames: FRAMES, fps: 24, camera: new THREE.PerspectiveCamera(), frame(f) {
		car.position.set(-6 + f * 0.2, Math.abs(Math.sin(f / 5)), -3 + f * 0.05);
		car.rotation.y = f * 0.03;
		car.children[0].rotation.x = f * 0.1;
		post.children[0].rotation.y = f * 0.1;
	} };
});
const rows = source.createDocument().scenes[0].objects, car = rows.find(row => row.name === "Car");
const path = { points: [{ x: 0, y: 0, z: 0 }, { x: 3, y: 0, z: 2 }, { x: 3, y: 0, z: 7 }], faceTravel: true };
const take = { duration: (FRAMES - 1) / 24, frameCount: FRAMES };

// As SetProps draws it: the record's place, the holder in it, the content in that.
function drawn(row) {
	const place = new THREE.Group(), holder = new THREE.Group(), stage = new THREE.Scene();
	const entry = source.instances.instance(source.instances.bindingFor(row), row.id);
	place.matrixAutoUpdate = holder.matrixAutoUpdate = false;
	stage.add(place.add(holder.add(entry.content)));
	const unmount = entry.mount(holder);
	entry.follow(row.path);
	return { unmount, follow: entry.follow, root: entry.content.children[0], at(frame) {
		source.seek(frame);
		const travel = sceneObjectTravelMatrixAt([row], row.id, frame, take);
		place.matrix.copy(travel ?? new THREE.Matrix4().makeTranslation(row.x, row.y, row.z));
		stage.updateMatrixWorld(true);
		const root = this.root, front = new THREE.Vector3(0, 0, 1).transformDirection(root.matrixWorld);
		return { p: root.getWorldPosition(new THREE.Vector3()), yaw: Math.atan2(front.x, front.z) * 180 / Math.PI, box: source.instances.boxOf(row.id) };
	} };
}
const near = (a, b, what) => assert.ok(Math.abs(a - b) < 1e-6, `${what}: ${a} is not ${b}`);
const frames = Array.from({ length: FRAMES }, (_, f) => f), jump = f => Math.abs(Math.sin(f / 5));

function keepsTo(row, view, height, turned = true) {
	for (const f of frames) {
		const on = objectTransformAt(row, f, take), { p, yaw } = view.at(f);
		near(p.x, on.x, `x at ${f}`); near(p.z, on.z, `z at ${f}`); near(p.y, on.y + height(f), `height at ${f}`);
		if (turned) near(Math.sin((yaw - on.rot) * Math.PI / 180), 0, `front at ${f}`);
	}
}

const own = drawn(car);
for (const f of [0, 20, 47]) near(own.at(f).p.x, -6 + f * 0.2, "without a path the code moves it");
own.unmount();

const routed = { ...car, path }, view = drawn(routed);
keepsTo(routed, view, jump);
assert.ok(Math.abs(view.root.children[0].rotation.x) > 1, "its parts keep moving");
console.log("PASS the path alone moves it, and it keeps its jumps and its parts' movement");

for (const f of [0, 13, 47]) {
	const [{ middleAt }] = withMiddles([routed], new Set([routed.id]), source), { box } = view.at(f), middle = middleAt(f);
	const at = objectPointAt([routed], routed, middle, f, take), centre = box.getCenter(new THREE.Vector3());
	near(at.x, centre.x, `followed x at ${f}`); near(at.z, centre.z, `followed z at ${f}`);
}
console.log("PASS a camera that follows it looks where it is drawn");

view.follow(null);
source.seek(30);
near(new THREE.Vector3().setFromMatrixPosition(view.root.parent.parent.matrix).length(), 0, "the path is gone");
view.unmount();
const climb = { ...car, path: { ...path, points: path.points.map((point, i) => ({ ...point, y: i })) } }, up = drawn(climb);
keepsTo(climb, up, () => 0);
up.unmount();
const still = { ...car, path: { ...path, faceTravel: false } }, turning = drawn(still);
keepsTo(still, turning, jump, false);
assert.ok(turning.at(47).yaw - turning.at(0).yaw > 70, "without Face travel the code still turns it");
turning.unmount();
console.log("PASS a climbing path sets the height, and without Face travel the code turns it");

const copy = { ...car, id: "copy", sourceRoot: car.id, path }, first = drawn(car), second = drawn(copy);
keepsTo(copy, second, jump);
near(first.at(40).p.x, 2, "the original goes its own way");
console.log("PASS a copy with a path leaves the original alone");
