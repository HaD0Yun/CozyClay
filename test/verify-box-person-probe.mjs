// Box previs: the probe the cast domain and the binding read (src/box-person-probe.js installBoxPersonProbe), over the
// drawn set of the scene the page's viewport session draws (kernelSetView: crate cc-measure page.rs). The set's columns,
// level rays and fronts are the kernel's (page_scene.rs SetView); the facts over them are cc-measure person.rs.
import assert from "node:assert/strict";
import { installBoxPersonProbe } from "../src/box-person-probe.js";

// The probe the cast domain and the binding read, over the scene the page's viewport
// session draws (kernelSetView, src/kernel/measure-kernel.js). No session draws here: it answers as for a stage that
// draws no set (the floor, and no facts of the set).
const probe = installBoxPersonProbe();
assert.equal(globalThis.__cozyclayBoxPerson, probe);
assert.deepEqual(probe.restHeight("sit", 0, 0.05, 0), { y: 0, on: null });
const facts = probe.boxPersonFacts({ characters: [{ id: "p1", model: "proxy-figure", x: 0, z: 0.05, rot: 0, posture: "sit", y: 0.46, layer: { waypoints: [] } }], objects: [{ id: "chair", name: "Chair", x: 0, y: 0, z: 0, rot: 0 }], frameCount: 24 });
assert.equal(facts.size, 0, "no drawn set: no facts");
delete globalThis.__cozyclayBoxPerson;
console.log("PASS box person probe: with no drawn set it answers the floor and no facts");
