// Box previs: what a capsule figure rests on and what its path crosses (src/box-person-path.js), over a stand-in set:
// a chair seat 0.46 m high at x 0..0.5, z 0..0.5, and a table top 0.75 m high at x 2..3, z -1..1.
import assert from "node:assert/strict";
import { legFacts, pathFacts, restHeight, seatFact, standFact } from "../src/box-person-path.js";
import { sampleRootPath } from "../src/root-path.js";
import { boxPathTold } from "../bin/agent/agent-view.mjs";

const surfaceBelow = (x, z, fromY) => {
	const hits = [];
	if (x >= 0 && x <= 0.5 && z >= 0 && z <= 0.5 && fromY > 0.46) hits.push({ y: 0.46, id: "chair-1" });
	if (x >= 2 && x <= 3 && z >= -1 && z <= 1 && fromY > 0.75) hits.push({ y: 0.75, id: "table-1" });
	return hits.sort((a, b) => b.y - a.y)[0] ?? { y: 0, id: null };
};

assert.deepEqual(restHeight("sit", 0.25, 0.25, surfaceBelow), { y: 0.46, on: "chair-1" }, "sits on the seat under it");
assert.deepEqual(restHeight("sit", 5, 5, surfaceBelow), { y: 0, on: null }, "nothing under it: the floor");
assert.deepEqual(restHeight("stand", 0.25, 0.25, surfaceBelow), { y: 0, on: null }, "standing: the floor");
assert.deepEqual(restHeight("lie", 2.5, 0, surfaceBelow), { y: 0.75, on: "table-1" });

const through = legFacts({ from: { frame: 0, x: -1, z: -0.2 }, to: { frame: 96, x: 5, z: -0.2 }, surfaceBelow });
assert.equal(through.length, 1);
assert.match(through[0], /^walks through table-1 \(top 0\.75 m\) around frames \d+-\d+; route around it/);
assert.deepEqual(legFacts({ from: { frame: 0, x: 0, z: -3 }, to: { frame: 96, x: 0, z: 3 }, surfaceBelow }).filter(f => f.includes("table")), [], "a path past the table crosses nothing");
assert.deepEqual(legFacts({ from: { frame: 0, x: 0.25, z: -2 }, to: { frame: 48, x: 0.25, z: 0.25 }, arrive: "sit", surfaceBelow }), [], "the last metre onto a seat is not crossing it");
assert.match(legFacts({ from: { frame: 0, x: 0, z: 0 }, to: { frame: 48, x: 2, z: 0 }, posture: "sit", surfaceBelow })[0], /^moves 2 m while sitting \(frames 0-48\)/);
assert.match(standFact(2.5, 0, surfaceBelow), /^stands inside table-1/);
assert.match(standFact(0.25, 0.25, surfaceBelow), /^stands inside chair-1/, "a chair is an object to stand in too");
assert.equal(standFact(5, 5, surfaceBelow), null);
// the whole path: a figure that starts seated and walks off without standing up is told; walking to a seat and sitting is not
const seatedStart = pathFacts({ start: { frame: 0, x: -2, z: 3 }, basePosture: "sit", pins: [{ frame: 60, x: 0.25, z: 0.6 }, { frame: 72, x: 0.25, z: 0.25, posture: "sit" }], surfaceBelow });
assert.match(seatedStart.join("\n"), /moves [\d.]+ m while sitting \(frames 0-60\)/);
assert.deepEqual(pathFacts({ start: { frame: 0, x: -2, z: 3 }, pins: [{ frame: 60, x: 0.25, z: 0.6 }, { frame: 72, x: 0.25, z: 0.25, posture: "sit" }], surfaceBelow }), [], "walk up, then sit: nothing to tell");
// a receipt's facts ride as a guide entry in a box project only
const receipt = { ok: true, summary: "Added A's root waypoint 1 at frame 60 (x 1, z 0); warning: moves 2 m while sitting (frames 0-60)." };
assert.match(boxPathTold(true, "run_action", { action: "character.addWaypoint", args: { characterId: "A" } }, receipt).guide["path of A"], /^moves 2 m while sitting \(frames 0-60\)\. Fix these before you finish\.$/);
assert.equal(boxPathTold(false, "run_action", { action: "character.addWaypoint", args: { characterId: "A" } }, receipt), receipt);
// a chair whose back (0.9 m) stands on its -z side: sitting facing -z faces into it
const chair = (x, z, fromY) => (x >= -0.25 && x <= 0.25 && z >= -0.3 && z <= -0.2 && fromY > 0.9 ? { y: 0.9, id: "chair-2" } : x >= -0.25 && x <= 0.25 && z >= -0.25 && z <= 0.25 && fromY > 0.46 ? { y: 0.46, id: "chair-2" } : { y: 0, id: null });
assert.match(seatFact({ x: 0, z: 0, y: 0.46, heading: 180, on: "chair-2", surfaceBelow: chair }), /^sits facing into the backrest of chair-2: give the sitting pin heading 0 /);
assert.equal(seatFact({ x: 0, z: 0, y: 0.46, heading: 0, on: "chair-2", surfaceBelow: chair }), null, "back to the backrest: nothing to tell");
// a pin's heading takes over at its frame; on the way it faces where it goes
const walker = { x: 0, z: 0, rot: 0, layer: { waypoints: [{ frame: 48, x: 0, z: 2, heading: 180 }] } };
assert.equal(sampleRootPath(walker, 24).heading, 0, "walking toward +z faces +z");
assert.equal(sampleRootPath(walker, 48).heading, 180, "at the pin it turns to the pin's heading");
console.log("PASS box person path: rest heights, walking through, moving while seated, standing inside");
