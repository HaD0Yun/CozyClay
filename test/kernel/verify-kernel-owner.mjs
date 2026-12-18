#!/usr/bin/env node
// The page as the owner (src/kernel/scene-kernel.js over the WASM kernel, an in-memory page and storage): an edit the
// Studio's stores take but the kernel's patch check refuses (a pin two frames after the pin before it, which the
// Studio keeps) stays as the page made it, and the kernel takes the page's whole document as one step of its history:
// undo takes the pin back, redo puts it in again, and a second page opened on the kept journal (a reload) finds
// the same document, history and checkpoint. The timeline made shorter than a pin's frame, which the kernel refused
// in round 1, is an ordinary patch since its timeline op does what the Studio does (CONTRACT-HUMAN.md 10a, 10.5).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { loadKernelWasm } from "../../src/kernel/kernel-wasm.js";
import { createSceneKernel } from "../../src/kernel/scene-kernel.js";
import { activeScene, sceneDifferences } from "../../src/kernel/kernel-doc.js";

const kernel = await loadKernelWasm();
const fixture = JSON.parse(readFileSync(new URL("../../native/kernel/fixtures/01-sit-walk.cclayproject", import.meta.url), "utf8"));
const memory = new Map(), storage = { getItem: key => memory.get(key) ?? null, setItem: (key, value) => memory.set(key, String(value)) };
const makePage = scene => ({
	scene, notes: [],
	read() { const self = this; return { key: self.scene.id, scene: self.scene, name: fixture.name, get document() { return { ...fixture, scenes: { ...fixture.scenes, scenes: [self.scene] } }; } }; },
	apply(next) { this.scene = JSON.parse(JSON.stringify(next)); },
	composing: () => false, notify(message) { this.notes.push(message); }, carry() {},
});
const flush = () => new Promise(resolve => setTimeout(resolve, 10));
const equal = (page, bridge, label) => { assert.deepEqual(sceneDifferences(page.scene, activeScene(bridge.call("doc").document)).filter(r => !r.path.startsWith("shotDocument.waypoints")), [], label); console.log(`PASS ${label}`); };

const page = makePage(JSON.parse(JSON.stringify(activeScene(fixture))));
const bridge = createSceneKernel({ page, kernel, storage, session: "owner-a" });
await bridge.own();
equal(page, bridge, "open: the kernel holds the page's scene");
await bridge.checkpoint("start");
// the Studio takes a pin two frames after the last one (pins at 30 and 116); the kernel's patch check refuses it
const pins = scene => scene.stage.characters[0].layer.waypoints.map(w => w.frame);
page.scene = { ...page.scene, stage: { ...page.scene.stage, characters: page.scene.stage.characters.map((c, i) => (i ? c : { ...c, layer: { ...c.layer, waypoints: [...c.layer.waypoints, { ...c.layer.waypoints.at(-1), id: "waypoint-page-1", frame: 118 }] } })) } };
bridge.settled(); await flush();
assert.deepEqual(pins(page.scene), [30, 116, 118], "the page keeps the user's edit");
assert.deepEqual(page.notes, [], "nothing is told to the user: the edit went in");
assert.equal(bridge.adopted().length, 1);
assert.match(bridge.adopted()[0].reason, /118/);
equal(page, bridge, "a refused patch: the kernel takes the page's whole document");
await bridge.undo();
assert.deepEqual(pins(page.scene), [30, 116]);
equal(page, bridge, "undo takes the pin back");
await bridge.redo();
assert.deepEqual(pins(page.scene), [30, 116, 118]);
equal(page, bridge, "redo puts it in again");
// the Studio shortens the timeline and trims the shot (shot.setTimeline); the pins stay where they are, and the kernel
// takes it as a patch
page.scene = { ...page.scene, shotDocument: { ...page.scene.shotDocument, frameCount: 24, shots: page.scene.shotDocument.shots.map(s => ({ ...s, endFrame: 23 })) } };
bridge.settled(); await flush();
assert.equal(page.scene.shotDocument.frameCount, 24, "the page keeps the shorter timeline");
assert.equal(bridge.adopted().length, 1, "a timeline shorter than a pin's frame is a patch the kernel takes");
equal(page, bridge, "a shorter timeline is an ordinary patch");
await bridge.undo();
assert.equal(page.scene.shotDocument.frameCount, 360);
equal(page, bridge, "undo puts the timeline back");
await bridge.redo();
assert.equal(page.scene.shotDocument.frameCount, 24);
equal(page, bridge, "redo shortens it again");
// a later ordinary edit is a patch again
page.scene = { ...page.scene, objects: page.scene.objects.map((o, i) => i ? o : { ...o, x: 1 }) };
bridge.settled(); await flush();
equal(page, bridge, "the next edit is an ordinary patch");
const list = bridge.list();
// a reload: a new page on the same storage continues the journal
const again = makePage(JSON.parse(JSON.stringify(page.scene)));
const reloaded = createSceneKernel({ page: again, kernel, storage, session: "owner-b" });
await reloaded.own();
const listed = reloaded.list();
assert.equal(listed.undo, list.undo, "the undo history survives");
assert.deepEqual(listed.checkpoints.map(c => c.name), ["start"]);
equal(again, reloaded, "a reload continues the same history");
await reloaded.rollback("start");
assert.equal(again.scene.shotDocument.frameCount, 360);
equal(again, reloaded, "rollback to the checkpoint made before the adopted step");
