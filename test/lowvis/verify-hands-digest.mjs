#!/usr/bin/env node
// A spec that uses none of the words for a prop's own axes (aim {x, y, z}), a prop riding on another (ride), a place
// on the own body ({joint}) or an elbow target (elbowL / elbowR) compiles to exactly the clip and the aux it compiled
// to before those words: sha256 of every engine demo's serialized clip and aux, taken at the commit before them.
// The one note that changed with them (notes.js, stored in every clip) is put back to its old text before hashing.
// Pinned again when the reach entries got the facts of their reasons (aux.reach: t, r, beyond, bend, ...; the object
// demo's two rows from frames inside an overshooting blend are gone); the clips stayed byte for byte (verify-body-start.mjs).
// Pinned again when an arm's entries also carried the reach assist's drop; clips and every entry's {key, d} the same.
// The aux numbers are rounded to 5 decimals (10 µm), as serializeClip rounds the clip: arm64 and x86_64 differ in the
// last bit of some doubles (aux.reach distances near 0 differ by up to 5e-16 m), which raw doubles would hash apart.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { serializeClip } from "../../src/lowvis/clip.js";
import { DEMO_IDS } from "../../src/lowvis/demos.js";
import { NOTES } from "../../src/lowvis/engine-simple/notes.js";

const OLD_NOTE = "elbow and knee directions come from one fixed pole hint; there is no hands-on-hips or crossed-arms pose";
// (the knee half of it was said again when a knee's side came from knee.js: was "knee directions come from one fixed pole hint; ...")
const NEW_NOTE = "the side a knee bends to is the engine's: no spec word sets it; an elbow's too unless pose elbowL / elbowR gives it a target";
assert.ok(NOTES.includes(NEW_NOTE), "the clip's notes say that an elbow can be given a target");
// the note that changed with a prop held by several hands (share.js) goes back to its old text too
const OLD_HELD = "a prop in one hand is held by that hand only (no second hand on the grip); its long axis must be its z axis";
const NEW_HELD = "a held prop has no weight and pulls no body: it goes where the hands that hold it put it";
assert.ok(NOTES.includes(NEW_HELD), "the clip's notes say what a prop held by several hands does");
// and so does the run note, said again when a run came to move by captured runs (gait-data.js)
const OLD_RUN = "run is a short-stride jog at the demo's speed (about 1.2 m/s)";
const NEW_RUN = "a run's steps, pelvis, chest and arms follow captured runners of its speed, about 2 to 5 m/s for a body of scale 1 (slower or faster is not captured); its start and its stop (where it has one) take half a second, as a walk's do";
assert.ok(NOTES.includes(NEW_RUN), "the clip's notes say what a run follows");
// and the kneel note, said again when the two legs of a posture change came apart (legs.js)
const KNEEL_WAS = "kneel is symmetric (both knees together); lying down is one blended roll, not a hand-supported descent";
const KNEEL_NOW = NOTES.find(n => n.startsWith("with the feet side by side a kneel's two knees"));
assert.ok(KNEEL_NOW, "the clip's notes say how far apart a kneel's knees come down");

// pinned again when a walk's sway changed (a walk's sway grows with its walking share, unless the walk begins the clip;
// upper-layer keys flow on into the next; push the same): was
// locomotion 4b102ce7..., sit 1da2ec2b..., object 45d87982..., duo 45330261..., push 4f65ce12..., chop a773f584..., bowl 75232c8f...
// locomotion, sit and bowl pinned again when a run came to move by captured runs (locomotion: its run, frames 153-313)
// and a plant of any travel came to stay in the air until the pelvis is within a steady pace's reach of it (sit: frames
// 231-245, bowl: 70-83; the other four demos are the same clips): were locomotion bdc5009b..., sit 3bcc2356..., bowl c3bd1854...
// locomotion, sit, object, duo and push again when a walk, run or push along a path came to lower its pelvis over the
// frames around a planted foot's reach (leg-reach.js; chop and bowl are the same clips): were locomotion dadc255a...,
// sit 052113b9..., object 4732cdec..., duo 14533d7f..., push 4f65ce12...
// object, duo, push, chop and bowl again when a pose key's inout blend became the minimum-jerk curve (math.js poseEase);
// were object 247e8822..., duo 9245a20f..., push 06c15ee4..., chop 5744cf77..., bowl 1370d146...
// object, push, chop and bowl again when a holding hand came to turn its palm toward the face it holds (hand-hold.js:
// only the two hand joints' turns differ, on the frames of a hold and next to it; every position, every other turn and
// every prop is the same value); were object b101a21b..., push e13803c6..., chop a0bb8b42..., bowl aec26355...
// and so is the hand note, said again with that turn (the other three demos keep their digests through it)
const HAND_WAS = "no fingers and no wrist detail: a hand is one box aligned with the forearm", HAND_NOW = "no fingers: a hand is one box, along the forearm except around a hold";
assert.ok(NOTES.includes(HAND_NOW), "the clip's notes say where a hand lies along the forearm");
// object, duo, push, chop and bowl again when the reach assist came to lower a body by its trunk first and to keep it over its feet (low-reach.js; in each of them the assist was engaged before too, and the clip differs from its first such frame on);
// were object a43c82ea..., duo b572757b..., push 05a23ffc..., chop 337f4fdc..., bowl a62f5262...
const BEFORE = {
	locomotion: "25adda4c12d033c444a8c5e6b6aa10a932681f7f69f65c0dda38a67d32b0359c", // was f816b718... before two legs of a chain met at the slower leg's mean speed (gait.js travel)
	sit: "f3d848e6349284f559671dd57d62ecf74b1ca99b2c29b2749781b23fcd0ba85f", // was 4bcdb0fe... before its sit, stand and kneel had a leading leg and a pelvis roll (legs.js)
	object: "2050882fa29e85c751bf27ff75df5e1ef89f8ec536828998b260f798ff7ebe07", // pinned again when aux.placed entries named who placed (who, held); clip and miss the same
	// duo, chop and bowl pinned again with the counted walk (verify-counted-walk.mjs; their walks with steps or facing changed)
	duo: "3ac579fcf315231a41344e4ea96a8efbbe26259b712c5c8c09d22c3ff105d1d8", // was 5847f33d... before a hand target on a surface became the palm's place (engine-simple/touch.js); was 0a1c7791..., then a4a10796... (the counted walk before its repairs), then 105d53d3... (before a burst was fitted to how far its feet trail the hips)
	push: "8f504fe37598749cc15fd45309d5b7f0a1d41841771500db201f0286c3c3042f", // was d17d6dc7... with the join alone (flow.js joinKeys: its right hand at frame 309, the key before it measured on its frame), 76fbf6c5... with the palm's place alone (engine-simple/touch.js), d6a33490... before both; b503708b... with the palm turn alone, b90946c6... with the chain's meeting speed alone; was e13803c6... before two legs of a chain met at the slower leg's mean speed (gait.js travel)
	chop: "a7aef583360ebc8968938745af4383290a58a90500cf863eef4ab039e0307924", // was 22537e67... before a hand target on a surface became the palm's place (engine-simple/touch.js); was 623cc406..., then 3b131397..., then 7edaa06c... (before a prop key started where the key before has the prop), then 721996eb... (before a hand took a prop as it lies)
	bowl: "9727f05ed19b52f7039365d4f7184e3771b6083142411418ccd107d928ca3931", // was 6fa29d71... before a hand target on a surface became the palm's place (engine-simple/touch.js); was 9cda1765..., then 8b1243fc..., then 11ba09d1... (before a prop key started where the key before has the prop), then cff65983... (before a hand took a prop as it lies)
};
// the keyed-prop note no longer names one demo's objects (engine-simple/notes.js): put back to its old text before hashing
const KEYED_WAS = "a keyed prop (the falling trunk, the pins) follows its keys; nothing checks that it misses the figure, and the frame a rolling prop hits something is written in the spec by hand";
const KEYED_NOW = "a keyed prop follows its keys; nothing checks that it misses the figure, and the frame a rolling prop hits something is written in the spec by hand";
// the release note, said again when it came to say that a plain release leaves the prop where it is (notes.js, stored in every clip)
const RELEASE_WAS = "a released prop keeps the hand's velocity exactly, so a swing that is not straight sends it off line";
const RELEASE_NOW = "a released prop stays where it is let go, in the air too; one released with roll: true keeps the hand's velocity exactly, so a swing that is not straight sends it off line";
const round5 = (_, v) => (typeof v === "number" ? Math.round(v * 1e5) / 1e5 : v);
const now = {};
for (const demo of DEMO_IDS) {
	const { default: spec } = await import(`../../src/lowvis/engine-simple/demos/${demo}.js`);
	const { clip, aux: { seats, walks, ...aux } } = buildClip(spec); // aux.seats came later (verify-body-start.mjs pins it), aux.walks too (verify-counted-walk.mjs)
	assert.ok(Array.isArray(seats) && Array.isArray(walks), `${demo}: aux.seats and aux.walks are lists`);
	clip.notes = clip.notes.map(n => (n === KEYED_NOW ? KEYED_WAS : n === NEW_NOTE ? OLD_NOTE : n === NEW_HELD ? OLD_HELD : n === NEW_RUN ? OLD_RUN : n === KNEEL_NOW ? KNEEL_WAS : n === HAND_NOW ? HAND_WAS : n === RELEASE_NOW ? RELEASE_WAS : n));
	delete aux.legs; delete aux.assist; delete aux.aimed; // the reach assist's hinge and each hand's aim weight per frame came later (pi/held-rows.mjs) // each posture change's legs came later (legs-told.js)
	for (const p of clip.props) delete p.by; // what carries a moving prop on each frame came later (verify-prop-owner.mjs)
	for (const c of clip.characters) { delete c.holds; delete c.turns; } // which hands hold on each frame, and how each hold's palm is left, came later (engine-simple/hand-hold.js)
	now[demo] = createHash("sha256").update(serializeClip(clip)).update(JSON.stringify(aux, round5)).digest("hex");
}
if (process.argv.includes("--print")) { console.log(JSON.stringify(now, null, "\t")); process.exit(0); }
for (const demo of DEMO_IDS) assert.equal(now[demo], BEFORE[demo], `${demo}: the same clip and aux as before the new words`);
console.log(`ok ${DEMO_IDS.length} demos: clip and aux byte for byte as before`);
console.log("PASS verify-hands-digest");
