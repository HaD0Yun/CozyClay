// Box previs: the Studio's view of the drawn set (src/box-person-probe.js setView) over a three.js scene as props.jsx
// draws it: a group per object (userData.sceneObjectId) holding its meshes. A column answers the solid each mesh fills,
// a level ray what it meets, front the object's local +z; the records correct an object this same call moved or removed,
// which the stage draws only at the next render.
import assert from "node:assert/strict";
import * as THREE from "three";
import { installBoxPersonProbe, setView } from "../src/box-person-probe.js";

const material = new THREE.MeshBasicMaterial();
const box = (size, at) => { const mesh = new THREE.Mesh(new THREE.BoxGeometry(...size), material); mesh.position.set(...at); return mesh; };
const scene = new THREE.Scene();
// a chair at the origin: seat 0.5 x 0.06 x 0.5 at 0.40-0.46, its back on its -z side up to 0.95
const chair = new THREE.Group();
chair.userData.sceneObjectId = "chair";
chair.add(box([0.5, 0.06, 0.5], [0, 0.43, 0]), box([0.5, 0.49, 0.05], [0, 0.705, -0.275]));
scene.add(chair);
// a character's body is not an object of the set
const body = box([0.4, 1.7, 0.4], [3, 0.85, 0]);
scene.add(body);

const near = (a, b) => Math.abs(a - b) < 1e-6;
const view = setView(scene);
const seat = view.column(0, 0);
assert.equal(seat.length, 1);
assert.ok(seat[0].id === "chair" && near(seat[0].bottom, 0.4) && near(seat[0].top, 0.46), JSON.stringify(seat));
const back = view.column(0, -0.27).sort((a, b) => a.bottom - b.bottom);
assert.ok(near(back[0].bottom, 0.46) && near(back[0].top, 0.95), JSON.stringify(back));
assert.deepEqual(view.column(3, 0), [], "a body that is no object is not in the set");
assert.deepEqual(view.column(1, 1), []);
const behind = view.along({ x: 0, y: 0.7, z: 0 }, { x: 0, z: -1 }, 1);
assert.ok(behind[0].id === "chair" && near(behind[0].distance, 0.25), JSON.stringify(behind));
assert.ok(near(view.front("chair"), 0), "front is local +z");

// The records moved the chair to x 2 and turned it 90 degrees this call: measured there, before the stage draws it.
const moved = setView(scene, [{ id: "chair", x: 2, y: 0, z: 0, rot: 90, scaleX: 1, scaleY: 1, scaleZ: 1 }]);
assert.deepEqual(moved.column(0, 0), [], "no longer at the origin");
assert.ok(near(moved.column(2, 0)[0].top, 0.46), JSON.stringify(moved.column(2, 0)));
assert.ok(moved.column(1.73, 0).some(iv => near(iv.top, 0.95)), "its back turned to its -x side");
assert.ok(near(moved.front("chair"), 90));
assert.deepEqual(setView(scene, []).column(0, 0), [], "a removed record is not measured");
assert.deepEqual(setView(scene, [{ id: "chair", x: 0, z: 0, rot: 0, hidden: true }]).column(0, 0), [], "nor a hidden one");

// The probe the cast domain and the binding read: setView ported to the kernel, over the scene the page's viewport
// session draws (kernelSetView, src/kernel/measure-kernel.js). No session draws here: it answers as for a stage that
// draws no set (the floor, and no facts of the set).
const probe = installBoxPersonProbe();
assert.equal(globalThis.__cozyclayBoxPerson, probe);
assert.deepEqual(probe.restHeight("sit", 0, 0.05, 0), { y: 0, on: null });
const facts = probe.boxPersonFacts({ characters: [{ id: "p1", model: "proxy-figure", x: 0, z: 0.05, rot: 0, posture: "sit", y: 0.46, layer: { waypoints: [] } }], objects: [{ id: "chair", name: "Chair", x: 0, y: 0, z: 0, rot: 0 }], frameCount: 24 });
assert.equal(facts.size, 0, "no drawn set: no facts");
delete globalThis.__cozyclayBoxPerson;
console.log("PASS box person probe: columns, level rays and fronts over the drawn set, corrected by the records an edit just wrote");
