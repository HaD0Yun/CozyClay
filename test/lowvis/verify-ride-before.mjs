#!/usr/bin/env node
// Specs that use the prop words of before the ride on a joint (ride {on}, hold, carry, place, release) compile to the
// clip and aux they compiled to before it: sha256 of the serialized clip and the aux (numbers rounded to 5 decimals, as
// verify-hands-digest.mjs does, so the hash is the same on another CPU type), taken at the commit before the change. aux.rides, which came with it, and aux.walks (the counted walk's told lines), are left out.
// Every scene here is made up for this test.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { serializeClip } from "../../src/lowvis/clip.js";

const TABLE = { id: "desk", size: [1.0, 0.72, 0.5], at: [0, 0.36, 1.0] };
const CASES = {
	// a crate carried with a box riding on it, a second figure takes the box off and puts it on the desk
	rideCarry: [{ frames: 150, characters: [{ id: "p", at: [0, -0.4], heading: 0 }, { id: "q", at: [1.2, 1.4], heading: 225 }],
		props: [TABLE, { id: "crate", size: [0.4, 0.2, 0.3], at: [-0.2, 0.82, 0.95], moves: true }, { id: "box", size: [0.1, 0.12, 0.1], at: [-0.2, 0.98, 0.95], moves: true }] },
	{ p: [[0, "walk", { to: [-0.2, 0.45] }], [26, "pose", { hands: { prop: "crate" }, bow: 25, over: 12 }], [40, "carry", { prop: "crate", at: [0, 1.0, 0.4], over: 12 }], [56, "walk", { to: [0.9, 0.9], heading: 90 }]],
		q: [[90, "pose", { R: { prop: "box" }, over: 12 }], [102, "hold", { prop: "box", hand: "R" }], [106, "place", { prop: "box", at: [0.3, 0.78, 1.0], over: 18 }], [130, "pose", { R: "rest", over: 12 }]],
		box: [[0, "ride", { on: "crate" }]] }],
	// one hand holds at a place, both hands share, one hand lets go, a ride written while held starts at the let-go
	holdShare: [{ frames: 130, characters: [{ id: "p", at: [0, 0.3], heading: 0 }],
		props: [TABLE, { id: "tray", size: [0.45, 0.03, 0.3], at: [0, 0.735, 0.95], moves: true }, { id: "pot", size: [0.15, 0.15, 0.15], at: [0, 0.825, 0.95], moves: true }] },
	{ p: [[0, "hold", { prop: "tray", hand: "both", at: { L: [0.22, 0, 0], R: [-0.22, 0, 0] }, over: 20 }], [30, "pose", { bow: 10, over: 12 }], [40, "pose", { hands: [0.25, 0.25, 0.45], over: 20 }],
		[70, "release", { prop: "tray", hand: "L" }], [90, "release", { prop: "tray" }], [96, "pose", { hands: "rest", bow: 0, over: 16 }]],
	pot: [[0, "ride", { on: "tray" }]] }],
	// a roll and a keyed prop with a rider
	rollKey: [{ frames: 110, characters: [{ id: "p", at: [0, 0], heading: 90 }],
		props: [{ id: "ball", size: [0.2, 0.2, 0.2], at: [0.4, 0.95, 0.1], moves: true, shape: "sphere" }, { id: "plank", size: [0.6, 0.04, 0.2], at: [-0.8, 0.5, 0], moves: true }, { id: "can", size: [0.08, 0.12, 0.08], at: [-0.8, 0.58, 0], moves: true }] },
	{ p: [[0, "hold", { prop: "ball", hand: "R" }], [10, "pose", { R: [-0.2, 0.3, 0.5], over: 14, fast: true }], [26, "release", { prop: "ball", roll: true }]],
		plank: [[20, "move", { to: [-0.8, 0.9, 0.6], axis: [0, 1, 0], deg: 60, over: 40 }]], can: [[0, "ride", { on: "plank" }], [80, "tip", { pivot: [-0.8, 0.88, 0.6], axis: [1, 0, 0], deg: 30, over: 12 }]] }],
};
// the keyed-prop note no longer names one demo's objects (engine-simple/notes.js): put back to its old text before hashing
const KEYED_WAS = "a keyed prop (the falling trunk, the pins) follows its keys; nothing checks that it misses the figure, and the frame a rolling prop hits something is written in the spec by hand";
const KEYED_NOW = "a keyed prop follows its keys; nothing checks that it misses the figure, and the frame a rolling prop hits something is written in the spec by hand";
const round5 = (_, v) => (typeof v === "number" ? Math.round(v * 1e5) / 1e5 : v);
// all three again when a pose key's inout blend became the minimum-jerk curve (math.js poseEase); were rideCarry
// 0616df4b..., holdShare 417da90d..., rollKey 40e3f44e...; rideCarry once more (was 82262d13...) when a hand's blend to
// rest came to take that curve only as far as the most a hand moves per frame allows (its frames 131 to 141 differ)
// all three again when a holding hand came to turn its palm toward the face it holds (hand-hold.js: only the two hand
// joints' turns differ, on the frames of a hold and next to it); were rideCarry afd0634d..., holdShare fb77dcc7...,
// rollKey ceeabb82...; the hand note, said again with that turn, goes back to its text of then
// all three again when the reach assist came to lower a body by its trunk first and to keep it over its feet (low-reach.js; in each of them the assist was engaged before too, and the clip differs from its first such frame on);
// were rideCarry 451a6c0f..., holdShare 6f8e809b..., rollKey 34aed554...
const HAND_WAS = "no fingers and no wrist detail: a hand is one box aligned with the forearm", HAND_NOW = "no fingers: a hand is one box, along the forearm except around a hold";
const BEFORE = {
	rideCarry: "fe23bcde4fcfca598070e25901498fc88445a99c6202f8892c97afdae3999508", // was 7ca3906b... before a hand target on a surface became the palm's place (engine-simple/touch.js); the palm turn, the place and the chain's meeting speed together; 74d04cf8... without the meeting speed, 50a4e731... with that alone, f62a5577... with the palm turn alone, a9cbb268... with the place alone; was afd0634d... before a place sent a holding hand where the prop lands on its at (q's place of box, engine-simple/place.js: let go 59.0 mm off its at then, 16.1 mm now), and 89959d2b... while that point was found again from the hand's turn on every frame (q and box differ on f107-149 by up to 6.9 mm; 17.7 mm off); pinned again when a walk's sway changed (its walks: the sway by the walking share); was de27b72fcc147fb4..., then 89e7e80c... (before a hand took a prop as it lies), then e91d7ea8... (before a walk along a path lowered its pelvis over the frames around a planted foot's reach)
	holdShare: "a42bf150d8a49769b9053b9e42a917ec4f45dbd945c9e1275d11c472f8c53aba", // was c097fb1d... before a hand target on a surface became the palm's place (engine-simple/touch.js); was a301a50f... (before aux.grips said the frame a hand took hold; the clip is the same)
	rollKey: "40d06721656ae2b9171ff36533d190a4a1b7bdffcc6a14f777a82c0d8091fe31", // was e936dd54... before a hand target on a surface became the palm's place (engine-simple/touch.js); was 18b0abf9... (before a hand took a prop as it lies)
};
// the knee note said again when a knee's side came from knee.js (notes.js, stored in every clip) goes back to its text of then
const KNEE_WAS = "knee directions come from one fixed pole hint; an elbow's too unless pose elbowL / elbowR gives it a target";
const KNEE_NOW = "the side a knee bends to is the engine's: no spec word sets it; an elbow's too unless pose elbowL / elbowR gives it a target";
// and so does the run note, said again when a run came to move by captured runs (gait-data.js); these specs have no run
const RUN_WAS = "run is a short-stride jog at the demo's speed (about 1.2 m/s)";
const RUN_NOW = "a run's steps, pelvis, chest and arms follow captured runners of its speed, about 2 to 5 m/s for a body of scale 1 (slower or faster is not captured); its start and its stop (where it has one) take half a second, as a walk's do";
const KNEEL_WAS = "kneel is symmetric (both knees together); lying down is one blended roll, not a hand-supported descent";
// the release note, said again when it came to say that a plain release leaves the prop where it is (notes.js, stored in every clip)
const RELEASE_WAS = "a released prop keeps the hand's velocity exactly, so a swing that is not straight sends it off line";
const RELEASE_NOW = "a released prop stays where it is let go, in the air too; one released with roll: true keeps the hand's velocity exactly, so a swing that is not straight sends it off line";
const now = Object.fromEntries(Object.entries(CASES).map(([name, [scene, spec]]) => {
	const { clip, aux: { rides, walks, raised, ...aux } } = buildClip(structuredClone({ demo: name, ...spec }), scene); // aux.rides came with it (the rows of a ride); aux.walks came with the counted walk; aux.raised with the plants under a top (engine-simple/step-up.js: rideCarry tells a foot under the desk, its clip the same)
	assert.ok(Array.isArray(rides), `${name}: aux.rides lists its ride keys`);
	assert.ok(clip.notes.includes(KNEE_NOW), `${name}: the clip's notes have the knee note of now`);
	assert.ok(clip.notes.includes(RUN_NOW), `${name}: the clip's notes have the run note of now`);
	clip.notes = clip.notes.map(n => (n === KEYED_NOW ? KEYED_WAS : n === KNEE_NOW ? KNEE_WAS : n === RUN_NOW ? RUN_WAS : n === HAND_NOW ? HAND_WAS : n.startsWith("with the feet side by side a kneel's two knees") ? KNEEL_WAS : n === RELEASE_NOW ? RELEASE_WAS : n)); // the kneel note, said again with legs.js
	delete aux.assist; delete aux.aimed; // the reach assist's hinge and each hand's aim weight per frame came later (pi/held-rows.mjs)
	for (const p of clip.props) delete p.by; // what carries a moving prop on each frame came later (verify-prop-owner.mjs)
	for (const c of clip.characters) { delete c.holds; delete c.turns; } // which hands hold on each frame, and how each hold's palm is left, came later (engine-simple/hand-hold.js)
	return [name, createHash("sha256").update(serializeClip(clip)).update(JSON.stringify(aux, round5)).digest("hex")];
}));
if (process.argv.includes("--print")) { console.log(JSON.stringify(now, null, "\t")); process.exit(0); }
for (const name of Object.keys(CASES)) assert.equal(now[name], BEFORE[name], `${name}: the same clip and aux as before the ride on a joint`);
console.log(`ok ${Object.keys(CASES).length} specs with ride {on}, hold, carry, place and release: clip and aux byte for byte as before`);
console.log("PASS verify-ride-before");
