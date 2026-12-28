// A person the scene's code builds from groups is posed by hand: its joints are found, keys go on top of the code's own
// pose, and a camera can follow any object the code moves.
import { keyPose, partRows, poseFrames } from "../src/motion/fix-key-edits.js";
import { createFigureKeys } from "../src/scene-node/figure-keys.js";
import { mergedStretch } from "../src/scene-node/merged-motion.js";
import { movingStretches } from "../src/scene-node/body-motion.js";
import assert from "node:assert/strict";
import * as THREE from "three";
import { bodyPart, findFigures } from "../src/scene-node/figure-joints.js";
import { createSource } from "../src/scene-node/source.js";
import { solveIk } from "../src/motion/ik.js";
import { normalizeSceneObject } from "../src/scene-objects.js";
import { buildShotCameraTracks, castAimPoint, shotSubjectTrack } from "../src/camera-direction.js";
import { withMiddles } from "../src/scene-node/followed-objects.js";
import { createCameraBlock } from "../src/camera-block.js";

assert.deepEqual(bodyPart("subjectLeftUpperArm"), { part: "upper", side: "left" });
assert.deepEqual(bodyPart("R_KneeJoint"), { part: "shin", side: "right" });
assert.deepEqual(bodyPart("왼쪽 팔꿈치"), { part: "fore", side: "left" });
assert.equal(bodyPart("rightHandle"), null, "a handle is no hand");

const box = new THREE.BoxGeometry(1, 1, 1), paint = new THREE.MeshBasicMaterial();
const joint = (name, parent, x, y, z = 0) => { const node = new THREE.Group(); node.name = name; node.position.set(x, y, z); parent.add(node); return node; };
const part = (parent, y, height) => { const mesh = new THREE.Mesh(box, paint); mesh.scale.set(0.1, height, 0.1); mesh.position.y = y; parent.add(mesh); };
function body(parent, x, name) {
	const root = joint("", parent, x, 0), hips = joint(name("hips"), root, 0, 1), chest = joint(name("chest"), hips, 0, 0.4);
	part(hips, 0, 0.2); part(chest, 0, 0.4);
	for (const [side, s] of [["left", 1], ["right", -1]]) {
		const upper = joint(name(side + "UpperArm"), chest, s * 0.2, 0.1), fore = joint(name(side + "Forearm"), upper, 0, -0.3);
		part(upper, -0.15, 0.3); part(fore, -0.13, 0.26);
		const thigh = joint(name(side + "Thigh"), hips, s * 0.1, 0), shin = joint(name(side + "Shin"), thigh, 0, -0.45);
		part(thigh, -0.2, 0.4); part(shin, -0.2, 0.4);
	}
	return root;
}
const limbs = figure => [...figure.chains.keys()].sort();
const four = ["leftFoot", "leftHand", "rightFoot", "rightHand"];
{
	const [figure, ...rest] = findFigures(body(new THREE.Scene(), 0, name => name));
	assert.equal(rest.length, 0);
	assert.deepEqual(limbs(figure), four);
	assert.equal(figure.fkJoints.get("hips").bone.name, "hips");
	assert.ok(figure.chains.get("leftHand").bones[2].userData.limbTip, "an arm without a hand ends at the end of its forearm");
	const unnamed = findFigures(body(new THREE.Scene(), 0, () => ""));
	assert.deepEqual(limbs(unnamed[0]), four, "a body is known by its shape where nothing is named");
	const room = new THREE.Group();
	body(room, -1, name => name); body(room, 1, name => name);
	part(joint("table", room, 0, 0), 0.4, 0.8);
	const two = findFigures(room);
	assert.deepEqual(two.map(limbs), [four, four], "two people in one object are two bodies");
	assert.notEqual(two[0].figure, two[1].figure);
	const car = new THREE.Group();
	for (const x of [-1, 1]) for (const z of [-1, 1]) part(joint("wheel", car, x, 0.3, z), 0, 0.6);
	assert.deepEqual(findFigures(car), [], "a car has no body");
}

let code = 0;
const source = createSource(({ scene, person, group, mesh, THREE: T }) => {
	const man = person({ id: "man", name: "Man", height: 1.8 });
	for (const node of Object.values(man)) if (node !== man.root) mesh(node, new T.BoxGeometry(), new T.MeshBasicMaterial(), 0, -0.08, 0, 0.08, 0.16, 0.08);
	const car = group({ id: "car", name: "Car" }, scene, -6, 0, 0);
	mesh(car, new T.BoxGeometry(), new T.MeshBasicMaterial(), 0, 0.5, 0, 3, 1, 1.5);
	const camera = new T.PerspectiveCamera(40, 16 / 9);
	camera.position.set(0, 1.5, 8);
	return { scene, camera, frames: 120, cuts: [{ name: "One", start: 0 }],
		frame(f) { code++; man.leftUpperArm.rotation.x = f / 100; man.rightUpperArm.rotation.x = -f / 100; man.hips.rotation.y = f < 100 ? 0 : Math.PI; car.position.x = -6 + f * 0.1; } };
});
const { figures } = source, [man] = figures.list;
assert.equal(figures.list.length, 1);
assert.deepEqual(limbs(man), four, "person() makes a body the pose tools find");
assert.deepEqual(["hips", "spine", "chest", "neck", "head"].filter(id => !man.fkJoints.has(id)), []);
const arm = man.chains.get("leftHand"), hand = () => { arm.bones[2].updateWorldMatrix(true, false); return arm.bones[2].getWorldPosition(new THREE.Vector3()); };
let figureLayers = 0;
const updateFigure = man.figure.updateMatrixWorld.bind(man.figure);
man.figure.updateMatrixWorld = (...args) => { figureLayers += 1; return updateFigure(...args); };
const at = frame => { source.seek(frame); source.showFigures(); return hand(); };
source.seek(12);
const layersBeforeRepeat = figureLayers;
source.showFigures();
assert.equal(figureLayers, layersBeforeRepeat, "repeating a frame does not re-layer an unchanged figure");
const own = [0, 30, 60, 90].map(at);
// Code that turns the body right round by one angle finds the other two as it left them.
at(110);
assert.ok(at(60).distanceTo(own[2]) < 1e-9, "back from there it stands as before");
// one key, set at frame 30
at(30);
const goal = own[1].clone().add(new THREE.Vector3(0.2, 0.25, 0.1));
solveIk(arm, goal, { exactHinge: true });
assert.ok(hand().distanceTo(goal) < 1e-3, "the hand goes where it is dragged");
const first = { frame: 30, tracks: figures.tracks(man.id, 30, ["leftHand"]) };
figures.state(man.id, [first]);
const layersBeforeState = figureLayers;
source.showFigures();
assert.equal(figureLayers, layersBeforeState + 1, "a new pose state invalidates the frame layer");
assert.ok(hand().distanceTo(goal) < 1e-3, "the key gives back the pose it was made from");
const turnAt = frame => { at(frame); return arm.bones[0].quaternion.clone(); };
const change = frame => new THREE.Quaternion().setFromEuler(new THREE.Euler(frame / 100, 0, 0)).invert().multiply(turnAt(frame));
assert.ok(change(0).angleTo(change(30)) < 1e-4 && change(90).angleTo(change(30)) < 1e-4, "the change stays on while the code goes on moving the arm");
at(90); at(30);
assert.ok(hand().distanceTo(goal) < 1e-3, "going back and forth never adds it twice");
// a second key that takes the change away again
at(60);
const plain = { frame: 60, tracks: { leftHand: { ...first.tracks.leftHand, q: first.tracks.leftHand.baseQ } } };
figures.state(man.id, [first, plain]);
assert.ok(at(60).distanceTo(own[2]) < 1e-3 && at(90).distanceTo(own[3]) < 1e-3, "from there on the body is the code's own");
assert.ok(change(45).angleTo(new THREE.Quaternion()) > 0.01 && change(45).angleTo(new THREE.Quaternion()) < change(30).angleTo(new THREE.Quaternion()), "and between the two it eases out");
figures.state(man.id, []);
assert.ok(at(30).distanceTo(own[1]) < 1e-9, "without keys nothing is changed");

const record = { ...source.createDocument().scenes[0].objects[0], poseKeys: { body: [first], broken: [{ frame: "x" }] } };
assert.deepEqual(normalizeSceneObject(JSON.parse(JSON.stringify(record))).poseKeys, JSON.parse(JSON.stringify({ body: [first] })), "the keys are saved with the object");

// When the code moves a body is found bit by bit, and looking for it leaves the frame on screen and a drag on it alone.
assert.deepEqual(movingStretches([false, true, true, true, false, false, true, true]), [{ start: 0, end: 7 }], "a short rest does not end a movement");
assert.deepEqual(movingStretches([...Array(20).fill(false), true, ...Array(20).fill(false)]), [], "a jump at a cut is not one");
source.seek(30);
const held = man.fkJoints.get("head").bone, dragged = held.quaternion.set(0.1, 0, 0, 1).normalize().clone();
let stretches, bits = 0;
while (!(stretches = source.bodyMotion.step(0))) bits++;
assert.ok(bits > 50, "in many small bits");
assert.ok(stretches.get(man.id).length > 0 && stretches.get(man.id).every(({ start, end }) => start >= 0 && end < 120 && end > start), "the man moves: " + JSON.stringify(stretches.get(man.id)));
assert.ok(held.quaternion.angleTo(dragged) < 1e-6, "a drag nobody keyed yet is still there");
{
	// The editor puts a body on its stage while the search runs, and so below one more group.
	const still = createSource(({ scene, person }) => { const body = person({ name: "Guard", height: 1.8 }); return { scene, frames: 48, frame(f) { body.position.y = f < 40 ? 0 : (f - 40) / 10; } }; });
	still.createDocument();
	still.bodyMotion.step(0);
	let above = still.figures.list[0].figure;
	while (above.parent) above = above.parent;
	new THREE.Group().add(above);
	let seen;
	while (!(seen = still.bodyMotion.step(0)));
	assert.deepEqual([...seen.values()], [[{ start: 40, end: 47 }]], "that is not a movement");
}

// A drag is a pose with a rest key six frames to each side, where the body moves by itself: between them it comes in and goes out.
const { edit, stored } = (() => {
	let object = { id: man.owner }, scene = () => ({ objects: [object] });
	return { stored: () => object, edit: createFigureKeys({ editor: { scene, edit: change => { object = change(scene()).objects[0]; } }, source, frameCount: 120 }) };
})();
const show = () => { const { rows, merged } = edit.record(man.id); figures.state(man.id, rows, merged); };
const rowsNow = () => Object.fromEntries(partRows(edit.record(man.id).rows).map(({ part, dots }) => [part, dots.map(({ frame, rest }) => (rest ? "-" : "") + frame).join(" ")]));
edit.key(man.id, 30, first.tracks);
show();
assert.deepEqual(rowsNow(), { leftArm: "-24 30 -36" }, "one drag");
assert.deepEqual(poseFrames(edit.record(man.id).rows), [30]);
const strength = frame => change(frame).angleTo(new THREE.Quaternion()) / change(30).angleTo(new THREE.Quaternion());
assert.deepEqual([0, 24, 36, 90].map(frame => +strength(frame).toFixed(3)), [0, 0, 0, 0], "beyond six frames the body is the code's own");
assert.ok(at(30).distanceTo(goal) < 1e-3 && strength(27) > 0.4 && strength(27) < 0.6 && strength(33) > 0.4 && strength(33) < 0.6, "it blends in and out");
// pulling a rest key away makes the blend longer
edit.move(man.id, "leftArm", 36, 60);
edit.move(man.id, "leftArm", 24, 26);
show();
assert.deepEqual(rowsNow(), { leftArm: "-26 30 -60" });
assert.ok(Math.abs(strength(45) - 0.5) < 0.05 && strength(24) === 0, "thirty frames to go out, four to come in");
edit.move(man.id, "leftArm", 30, 40);
assert.deepEqual(rowsNow(), { leftArm: "-36 40 -70" }, "a pose takes its blend along");
edit.move(man.id, "leftArm", 40, 50, true);
assert.deepEqual(rowsNow(), { leftArm: "-36 40 50 -80" }, "a copy holds the pose between the two");
edit.move(man.id, "leftArm", 36, 110);
assert.deepEqual(rowsNow(), { leftArm: "-39 40 50 -80" }, "a key never passes the next one");
edit.rest(man.id, "leftArm", 100);
edit.remove(man.id, null, 50);
edit.remove(man.id, null, 40);
assert.deepEqual([rowsNow(), stored().poseKeys], [{}, undefined], "rest keys go with the last pose");
// merged, the movement is the same on every frame, and there are no keys
edit.key(man.id, 30, first.tracks);
edit.move(man.id, "leftArm", 36, 50);
show();
const frames = Array.from({ length: 120 }, (_, frame) => frame), moving = frames.map(frame => at(frame).clone());
edit.merge(man.id, "leftArm");
show();
assert.deepEqual([rowsNow(), mergedStretch(edit.record(man.id).merged)], [{}, { start: 24, end: 50 }]);
assert.ok(frames.every(frame => at(frame).distanceTo(moving[frame]) < 1e-4), "the movement is what the keys made of it");
assert.deepEqual(normalizeSceneObject({ ...source.createDocument().scenes[0].objects[0], ...stored() }).poseMotion, stored().poseMotion, "it is saved with the object");
// new keys lie on top of it, and merge into it as well
at(40);
solveIk(arm, goal, { exactHinge: true });
edit.key(man.id, 40, figures.tracks(man.id, 40, ["leftHand"]));
show();
assert.ok(at(40).distanceTo(goal) < 1e-3 && at(30).distanceTo(moving[30]) < 1e-4);
const again = frames.map(frame => at(frame).clone());
edit.merge(man.id, null);
show();
assert.ok(frames.every(frame => at(frame).distanceTo(again[frame]) < 1e-4), "a second time too");
edit.clear(man.id);
const older = new Map([[24, new Map([["leftHand", { q: [] }]])], [25, new Map([["leftHand", { q: [] }]])]]);
keyPose(older, 60, new Map([["leftHand", { q: [] }]]), { last: 119, eases: true });
assert.deepEqual([...older].sort(([a], [b]) => a - b).map(([frame, entry]) => (entry.get("leftHand").fix.rest ? "-" : "") + frame).join(" "), "-18 24 25 -31 -54 60 -66", "keys without a blend get one");
show();
assert.ok(stored().poseMotion === undefined && at(30).distanceTo(own[1]) < 1e-9, "cleared, the body is the code's own again");

// The camera follows the car as the code drives it.
const { objects } = source.createDocument().scenes[0], car = objects.find(object => object.name === "Car");
const shot = { id: "s", startFrame: 0, endFrame: 119, cameraKeys: [], subjectIds: [car.id], camera: createCameraBlock({ mode: "follow", followCam: { distance: 8, height: 1.5 } }) };
const cast = { characters: [], objects: withMiddles(objects, new Set([car.id]), source), shots: [shot], frameCount: 120, fps: 24, activeId: null, clipOf: () => null };
const track = buildShotCameraTracks({ shots: [shot], subjectTrack: shotSubjectTrack(cast), fps: 24, aimAt: (id, frame) => castAimPoint(id, frame, cast) });
const middle = castAimPoint(car.id, 60, cast);
assert.ok(Math.abs(middle.x - 0) < 1e-6 && Math.abs(middle.y - 0.5) < 1e-6, "its middle at a frame is where the code has it");
assert.ok(Math.abs(track[110].pos.x - track[40].pos.x - 7) < 0.1 && Math.abs(track[110].pos.z - track[40].pos.z) < 0.05, "the camera goes along on the same side");
const seeks = code;
source.middleOf(car.id);
assert.equal(code, seeks, "the film is run through once for it");
assert.deepEqual(shotSubjectTrack({ ...cast, objects: objects.map(object => ({ ...object, hidden: true })) }).filter(Boolean), [], "a hidden object is not followed");
source.dispose();
console.log("PASS figures: joints found by name and by shape, keys over the code's pose, and a camera that follows a moving object");
