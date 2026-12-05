// Box previs: what a box person meets over its whole path (src/box-person-path.js), over stand-in sets of
// boxes: a sofa whose two cushions leave a seam over a lower base, a bed, a car with a solid body and a roof, a chair whose
// front is its local +z (its back on its -z side). The facts are measurements: no fix, no instruction.
import assert from "node:assert/strict";
import { boxPersonFacts, changedFacts, figureFacts, restHeight } from "../src/box-person-path.js";
import { judgeNextWaypoint } from "../src/motion/waypoints.js";
import { validateReceipt } from "../src/studio-agent-protocol.js";
import { boxPathTold } from "../bin/agent/agent-view.mjs";

// A set of axis-aligned boxes { id, min: [x, y, z], max: [x, y, z] }, read the way box-person-probe.js reads the stage.
const boxSet = (boxes, fronts = {}) => ({
	column: (x, z) => boxes.filter(b => x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2]).map(b => ({ id: b.id, bottom: b.min[1], top: b.max[1] })),
	along: (o, d, far) => boxes.flatMap(b => {
		if (o.y < b.min[1] || o.y > b.max[1]) return [];
		let lo = 0, hi = far;
		for (const [axis, at, dir] of [[0, o.x, d.x], [2, o.z, d.z]]) {
			if (Math.abs(dir) < 1e-9) { if (at < b.min[axis] || at > b.max[axis]) return []; continue; }
			const t1 = (b.min[axis] - at) / dir, t2 = (b.max[axis] - at) / dir;
			lo = Math.max(lo, Math.min(t1, t2)); hi = Math.min(hi, Math.max(t1, t2));
		}
		return lo <= hi && lo > 0 ? [{ id: b.id, distance: lo }] : [];
	}).sort((a, b) => a.distance - b.distance),
	front: id => fronts[id] ?? null,
});
const figure = (fields, pins = []) => ({ id: "p1", model: "proxy-figure", x: 0, z: 0, rot: 0, posture: "stand", ...fields, layer: { waypoints: pins } });
const kinds = facts => facts.map(f => f.kind);

// A seam between two cushions does not drop a seated box to the base under it: the height is the one under most of
// its footprint, where one ray at its middle would read the base.
const sofa = boxSet([
	{ id: "sofa", min: [-0.85, 0, -0.4], max: [0.85, 0.3, 0.4] },
	{ id: "sofa", min: [-0.85, 0.3, -0.4], max: [-0.01, 0.45, 0.4] },
	{ id: "sofa", min: [0.01, 0.3, -0.4], max: [0.85, 0.45, 0.4] },
	{ id: "sofa", min: [-0.85, 0, -0.55], max: [0.85, 0.85, -0.4] },
]);
assert.equal(Math.max(...sofa.column(0, 0).map(iv => iv.top)), 0.3, "the seam: only the base under the centre line");
assert.deepEqual(restHeight({ posture: "sit", x: 0, z: 0, heading: 0, set: sofa }), { y: 0.45, on: "sofa" }, "rests on the cushions, not in the seam");
const onSofa = figureFacts({ character: figure({ posture: "sit", z: -0.1, y: 0.45 }), frameCount: 48, set: sofa });
const sofaSupport = onSofa.find(f => f.kind === "support");
// the seam runs under the middle row of the 3 x 3 footprint grid
assert.match(sofaSupport.text, /^frames 0-47 sitting at y 0\.45: base on sofa 67%, 0\.15 m over sofa 33%$/);
assert.deepEqual(onSofa.filter(f => f.kind === "inside"), [], "the cushions overlap nothing");
assert.match(onSofa.find(f => f.kind === "facing").text, /its back is 0\.19 m from sofa behind it$/, "the back rest: 0.4 - 0.1 - 0.11 behind the box's back face");
assert.deepEqual(restHeight({ posture: "stand", x: 0, z: 0, set: sofa }), { y: 0, on: null }, "standing: the floor");
assert.deepEqual(restHeight({ posture: "sit", x: 5, z: 5, set: sofa }), { y: 0, on: null }, "nothing under it: the floor");

// Lying across a bed (the pin is the feet end, the box along the heading): the rest is the bed, and the facts say how
// much of the box hangs past its side.
const bed = boxSet([{ id: "bed", min: [-0.5, 0, -1], max: [0.5, 0.5, 1] }]);
assert.deepEqual(restHeight({ posture: "lie", x: -0.35, z: 0, heading: 90, set: bed }), { y: 0.5, on: "bed" });
const across = figureFacts({ character: figure({ posture: "lie", x: -0.35, rot: 90, y: 0.5 }), frameCount: 24, set: bed }), lying = across.find(f => f.kind === "support");
assert.deepEqual([lying.posture, lying.y], ["lie", 0.5]);
assert.match(lying.text, /^frames 0-23 lying at y 0\.5: body on bed 50%, 0\.5 m over the floor 50%$/);
assert.equal(lying.text.includes("the floor from"), false, "never a second, contrary rest");
const along = figureFacts({ character: figure({ posture: "lie", x: 0, z: -0.9, rot: 0, y: 0.5 }), frameCount: 24, set: bed }).find(f => f.kind === "support");
assert.match(along.text, /body on bed 100%$/, "lying along it: all on the bed");

// A seat inside a solid car body: sat at the seat's height, the box is inside the car's solid.
const car = boxSet([{ id: "car", min: [-0.9, 0.3, -2.25], max: [0.9, 0.8, 2.25] }, { id: "car", min: [-0.8, 1.0, -1], max: [0.8, 1.45, 1] }]);
const inCar = figureFacts({ character: figure({ posture: "sit", x: 0.4, y: 0.45 }), frameCount: 24, set: car });
const carInside = inCar.find(f => f.kind === "inside");
assert.equal(carInside.objectId, "car");
assert.equal(carInside.depthM, 0.35, "the box's solid share: 0.80 - 0.45 (the 0.9 m box stops under the roof at 1.0)");
assert.match(carInside.text, /^frames 0-23 sitting: overlaps car, up to 0\.35 m of the box's height$/);
assert.match(inCar.find(f => f.kind === "support").text, /base sunk into car 100%/);
assert.deepEqual(restHeight({ posture: "sit", x: 0.4, z: 0, set: car }), { y: 0.8, on: "car" }, "given no height it rests on the body's top: the model gives y, the facts measure it");

// A chair whose front is +z (its back at -z): seated facing +z the box's back is to the chair's back; facing -z it is not.
const chair = boxSet([{ id: "chair", min: [-0.25, 0, -0.25], max: [0.25, 0.46, 0.25] }, { id: "chair", min: [-0.25, 0.46, -0.3], max: [0.25, 0.95, -0.25] }], { chair: 0 });
const facing = heading => figureFacts({ character: figure({ posture: "sit", rot: heading, y: 0.46 }), frameCount: 24, set: chair });
const forward = facing(0).find(f => f.kind === "facing"), backward = facing(180).find(f => f.kind === "facing");
// the box's back face is 0.11 behind the pin, the chair's back 0.25 behind it
assert.deepEqual([forward.angleDeg, forward.backGapM, forward.objectId], [0, 0.14, "chair"]);
assert.match(forward.text, /^frames 0-23 sitting on chair: its front is 0 deg from chair's front \(local \+z\); its back is 0\.14 m from chair behind it$/);
assert.deepEqual([backward.angleDeg, backward.backGapM], [180, null]);
assert.match(backward.text, /its front is 180 deg from chair's front \(local \+z\); nothing of chair within 1 m behind its back$/);
assert.equal(facing(180).some(f => f.kind === "inside"), false, "the box is symmetric front to back: turned round it still fits the seat");
assert.equal(facing(0).some(f => f.kind === "inside"), false);
for (const facts of [facing(0), facing(180), across, inCar, onSofa]) for (const fact of facts) assert.doesNotMatch(fact.text, /fix|should|before you finish|give the|route around/i, "facts are measurements");

// The whole path: walking through the chair, then the seated span. Facts after a pin moves, and after a posture edit.
const walkIn = figure({ x: 0, z: 2 }, [{ frame: 48, x: 0, z: -1 }, { frame: 72, x: 0, z: 0, posture: "sit", y: 0.46, heading: 0 }]);
const walked = figureFacts({ character: walkIn, frameCount: 96, set: chair });
assert.ok(walked.some(f => f.kind === "inside" && /^frames \d+-\d+ walking: overlaps chair, up to 0\.\d+ m of the box's height/.test(f.text)), JSON.stringify(walked));
assert.ok(walked.some(f => f.kind === "support" && /^frames 72-95 sitting at y 0\.46: base on chair 100%/.test(f.text)), JSON.stringify(walked));
const set = chair, scene = characters => boxPersonFacts({ characters, objects: [{ id: "chair", name: "Chair" }], frameCount: 96, set });
const before = scene([walkIn]);
// the half second before the sit pin eases the hips down (root-path.js): those frames are measured too, at their own height
assert.ok(before.get("p1").some(f => f.kind === "support" && f.posture === "sit" && f.frames[0] < 72), JSON.stringify(before.get("p1")));
assert.match(before.get("p1").find(f => f.kind === "support" && f.posture === "sit" && f.frames[0] === 72).text, /base on chair "Chair" 100%/, "objects are named");
const movedPin = { ...walkIn, layer: { waypoints: [walkIn.layer.waypoints[0], { ...walkIn.layer.waypoints[1], x: 2 }] } };
const afterMove = scene([movedPin]), told = changedFacts({ before, after: afterMove, affectedIds: [] });
assert.ok(told.some(f => f.kind === "support" && /base 0\.46 m over the floor 100%/.test(f.text)), `a moved pin: the facts again, ${JSON.stringify(told)}`);
assert.deepEqual(changedFacts({ before, after: before, affectedIds: [] }), [], "nothing changed, nothing told");
assert.equal(changedFacts({ before, after: before, affectedIds: ["p1"] }).length, before.get("p1").length, "a named figure is told whole");
const standing = figure({ x: 0, z: 0 }), seated = { ...standing, posture: "sit", y: 0.46 };
const postureTold = changedFacts({ before: scene([standing]), after: scene([seated]), affectedIds: ["p1"] });
assert.deepEqual(kinds(scene([standing]).get("p1")), ["inside"], "standing in the chair: told once, as an overlap");
assert.ok(postureTold.some(f => f.kind === "support" && f.posture === "sit") && postureTold.some(f => f.kind === "facing"), JSON.stringify(postureTold));
assert.deepEqual(kinds(scene([figure({ x: 4 })]).get("p1")), ["clear"], "nothing to measure against: clear, said");
assert.equal(scene([{ ...figure({}), model: "x-bot-tpose" }]).size, 0, "a rig character is not measured here");

// A figure on a step is told what carries it; walking, by what carries it, not by shares that shift at an edge.
const steps = boxSet([{ id: "step", min: [-0.5, 0, -0.5], max: [0.5, 0.34, 0.5] }]);
assert.match(figureFacts({ character: figure({ y: 0.34 }), frameCount: 24, set: steps }).find(f => f.kind === "support").text, /^frames 0-23 standing at y 0\.34: feet on step 100%$/);
assert.match(figureFacts({ character: figure({ y: 0.5 }), frameCount: 24, set: steps }).find(f => f.kind === "support").text, /^frames 0-23 standing at y 0\.5: feet 0\.16 m over step 100%$/, "a given y is kept and measured");
assert.deepEqual(kinds(figureFacts({ character: figure({ x: -3 }, [{ frame: 48, x: -3, z: 3 }]), frameCount: 60, set: steps })), ["clear"], "walking on the floor past it: clear");

// Travel while seated: the posture holds until a later pin names another (root-path.js), and the facts say how far.
const slide = figure({ x: 0, z: 0, posture: "sit", y: 0.46 }, [{ frame: 24, x: 0, z: 0 }, { frame: 48, x: 0.5, z: 0 }]);
assert.ok(figureFacts({ character: slide, frameCount: 60, set: chair }).some(f => f.kind === "travel" && f.distanceM === 0.5 && /^frames 24-48: moves 0\.5 m while sitting$/.test(f.text)));

// A capsule figure's slow step is legal; a rig character's walk keeps its band.
const step = [{ frame: 24, x: 0, z: 0 }, { frame: 48, x: 0.3, z: 0 }];
assert.equal(judgeNextWaypoint(step[0], step[1], 24).ok, false, "rig: 0.3 m/s is below a walk");
assert.equal(judgeNextWaypoint(step[0], step[1], 24, null, { slowLegs: true }).ok, true, "capsule: a step aside");
assert.equal(judgeNextWaypoint(step[0], { frame: 28, x: 0.3, z: 0 }, 24, null, { slowLegs: true }).ok, false, "the pin gap still holds");
assert.equal(judgeNextWaypoint(step[0], { frame: 32, x: 9, z: 0 }, 24, null, { slowLegs: true }).ok, false, "and the top speed");

// The receipt carries them in their own field, apart from the 240-character summary; they ride a script as guide entries.
const receipt = { ok: true, commandId: "c1", receiptId: "r1", host: { workspaceId: "w", documentEpoch: "d1", sceneId: "s", sceneEpoch: "e1" }, status: "applied", authored: true,
	revision: { before: 1, after: 2 }, affectedIds: ["p1"], delta: [{ id: "p1", after: { name: "A", position: { x: 0, y: 0, z: 0 } } }], checks: { coverage: "studio-action:character.moveWaypoint" }, undo: { historyEntryId: "h1", entries: 1, canUndoDirect: true },
	warnings: [], mutated: true, action: "character.moveWaypoint", summary: "Moved A's root waypoint to frame 72 (x 2, z 0, y 0.46, sit from then on, facing 0 deg).", boxFacts: told };
assert.deepEqual(validateReceipt(receipt).boxFacts, told, "the receipt schema takes boxFacts");
assert.throws(() => validateReceipt({ ...receipt, boxFacts: [{ characterId: "p1", frames: [0], kind: "support", text: "x" }] }), /INVALID_RECEIPT|frames/);
const guided = boxPathTold(true, "run_action", { action: "character.moveWaypoint", args: { characterId: "p1" } }, receipt);
assert.equal(guided.guide["box facts of p1"], told.map(f => f.text).join("; "));
assert.doesNotMatch(guided.guide["box facts of p1"], /Fix these/);
const scripted = boxPathTold(true, "script", {}, { results: [{ value: receipt }] });
assert.ok(scripted.guide["box facts of p1"], "a nested answer's facts ride too");
assert.equal(boxPathTold(false, "run_action", {}, receipt), receipt, "a human project: nothing added");
assert.equal(boxPathTold(true, "inspect_studio", {}, { entities: [{ id: "p1", boxFacts: told }] }).guide, undefined, "a read answers them in place");
console.log("PASS box person facts: support over the body (seam, bed, car), overlap, facing and back gap, travel, change after edits, receipt field and guide");
