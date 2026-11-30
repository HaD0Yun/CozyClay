#!/usr/bin/env node
// A turned prop (src/lowvis/engine-simple, the scene's `turn`): a box [1, 0.5, 0.4] at turn 90 and a box [0.4, 0.5, 1]
// at turn 0 stand on the same footprint, so sitting on it, carrying it and pushing it give the same character joints.
// Without `turn` an existing scene builds as it did before turned props existed: the seven engine demos and the three
// scenes here match fingerprints taken from the engine at the commit before that change.
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { DEMO_IDS } from "../../src/lowvis/demos.js";

const scene = (prop, character) => ({ frames: 96, characters: [{ id: "a", ...character }], props: [{ id: "box", ...prop }] });
const TURNED = { size: [1, 0.5, 0.4], turn: 90 }, SQUARE = { size: [0.4, 0.5, 1] };
const CASES = {
	"sit on it": { character: { at: [0, 0.45], heading: 0 }, at: [0, 0.25, 0], moves: false,
		spec: { a: [[0, "idle"], [12, "sit", { on: "box" }], [70, "stand"]] } },
	"carry it": { character: { at: [0, -0.75], heading: 0 }, at: [0, 0.25, 0], moves: true,
		spec: { a: [[0, "idle"], [10, "pose", { hands: { prop: "box" }, bow: 40, over: 14 }], [26, "carry", { prop: "box", at: [0, 1.0, 0.45], over: 14 }], [44, "walk", { to: [0, 0.4] }]] } },
	"push it": { character: { at: [0, -0.85], heading: 0 }, at: [0, 0.25, 0], moves: true,
		spec: { a: [[0, "idle"], [8, "pose", { hands: { prop: "box", face: true }, over: 10 }], [20, "carry", { prop: "box", slide: true }], [24, "push", { to: [0, 0.6] }]] } },
};

const joints = clip => clip.characters.flatMap(c => Array.from(c.pos));
const worst = (a, b) => a.reduce((m, v, i) => Math.max(m, Math.abs(v - b[i])), 0);
/** Sum and sum of absolute values of every character and prop position: a fingerprint that survives the last-bit
 *  differences between machines (each sum is compared within 1e-6 per value). */
const fingerprint = clip => {
	const values = [...joints(clip), ...clip.props.flatMap(p => Array.from(p.pos))];
	return { n: values.length, sum: values.reduce((s, v) => s + v, 0), abs: values.reduce((s, v) => s + Math.abs(v), 0) };
};

const PRINT = process.argv.includes("--print"), built = {};
for (const [name, c] of Object.entries(CASES)) {
	const turned = buildClip(structuredClone({ ...c.spec, demo: "x" }), scene({ ...TURNED, at: c.at, moves: c.moves }, c.character)).clip;
	const square = buildClip(structuredClone({ ...c.spec, demo: "x" }), scene({ ...SQUARE, at: c.at, moves: c.moves }, c.character)).clip;
	built[name] = square;
	if (PRINT) continue;
	const off = worst(joints(turned), joints(square));
	const unturned = buildClip(structuredClone({ ...c.spec, demo: "x" }), scene({ size: TURNED.size, at: c.at, moves: c.moves }, c.character)).clip;
	const apart = worst(joints(unturned), joints(square)); // the turn is read: the same box left unturned gives another carry and push (a sit reads only the top and the centre)
	assert.ok(off < 0.001, `${name}: the turned box and the square box give the same joints within 1 mm (worst ${(off * 1000).toFixed(3)} mm)`);
	const moved = Math.hypot(...[0, 1, 2].map(k => square.props[0].pos.at(-3 + k) - square.props[0].pos[k]));
	if (c.moves) assert.ok(apart > 0.005, `${name}: the box [1, 0.5, 0.4] without its turn gives other joints (worst ${(apart * 1000).toFixed(1)} mm)`);
	if (c.moves) assert.ok(moved > 0.2, `${name}: the box moves (${moved.toFixed(3)} m)`);
	console.log(`ok ${name}: worst joint offset ${(off * 1000).toFixed(4)} mm (unturned ${(apart * 1000).toFixed(0)} mm)${c.moves ? `, box moved ${moved.toFixed(2)} m` : ""}`);
}

// fingerprints from the engine before turned props (tag plan-before), for scenes without `turn`
// pinned again when a walk's sway changed (a walk's sway grows with its walking share, unless the walk begins the
// clip; upper-layer keys that flow on into the next); were demo locomotion sum 28131.24091937811 abs 28401.80087036852; demo sit sum 16988.58993812318 abs 17320.271679534184; demo object sum 55091.27338733278 abs 55316.25554604278; demo duo sum 33152.77082839731 abs 34324.063255972105; demo push sum 16378.90072069702 abs 16937.86911301625; demo chop sum 8219.455195052107 abs 8965.554830944; demo bowl sum 24537.662118600478 abs 35986.80608473104; carry it sum 1297.472180864108 abs 2676.4528935573157; push it sum 644.6375135840353 abs 1815.2169889187685
// locomotion, sit and bowl pinned again when a run came to move by captured runs (locomotion) and a plant of any travel
// came to stay in the air until the pelvis is within a steady pace's reach of it (sit, bowl); were demo locomotion sum
// 28130.083676914313 abs 28399.302929434976; demo sit sum 16990.66750680106 abs 17321.00111858535; demo bowl sum
// 24528.879504649638 abs 35990.91364999904
// object, duo, push, chop, bowl, carry it and push it again when a pose key's inout blend became the minimum-jerk curve
// (math.js poseEase); were sums 55092.73264245062, 33153.92550688254, 16377.092472123106, 8232.0546934057,
// 24527.38707116872, 1297.0721141404108, 625.4388854867284
// object, duo, push, chop, bowl, carry it and push it again when the reach assist came to lower a body by its trunk first and to keep it over its feet (low-reach.js; in each of them the assist was engaged before too, and the clip differs from its first such frame on);
// were sums 55094.20210882394, 33154.93825697568, 16372.738284550618, 8231.602989234045, 24527.15826499436,
// 1299.053980120142, 626.6632761275832
const BEFORE = {
	// locomotion, sit, object, duo, push, carry it and push it again when a walk, run or push along a path came to lower
	// its pelvis over the frames around a planted foot's reach (leg-reach.js; chop and bowl are the same clips); were demo
	// locomotion sum 28147.99666942686 abs 28417.158837437884; demo sit sum 16992.174418004324 abs 17322.508029788616;
	// demo object sum 55092.74944710477 abs 55317.84371392813; demo duo sum 33154.01938041875 abs 34322.311784643236;
	// demo push sum 16378.90072069702 abs 16937.86911301625; carry it sum 1299.1545993132574 abs 2678.462190854703;
	// push it sum 644.6375135840353 abs 1815.2169889187685
	"demo locomotion": { n: 17136, sum: 28189.321505464068, abs: 28458.464917512254 }, // was sum 28145.690798960924 abs 28414.872381650166 before two legs of a chain met at the slower leg's mean speed (gait.js travel)
	"demo sit": { n: 19590, sum: 16974.846905918093, abs: 17308.935221001095 }, // was sum 16988.250627292415 abs 17318.571651827428 before its sit, stand and kneel had a leading leg and a pelvis roll (legs.js)
	"demo object": { n: 40323, sum: 55081.45449537157, abs: 55307.13136749726 },
	// duo, chop and bowl pinned again with the counted walk (verify-counted-walk.mjs); were sum 33296.306707722404,
	// 8217.462717724167, 24537.719764461508 and abs 34465.81906765248, 8963.464780009705, 35987.17491706315; again with its
	// repairs (were sum 33293.887403702, 8220.99382688072, 24526.158710004675); duo again when a burst was fitted to how
	// far its feet trail the hips (was sum 33295.85354092025, abs 34465.521872106176)
	// demo duo again before a hand target on a surface became the palm's place (engine-simple/touch.js); was sum 33153.056821619815 abs 34322.260449138594
	"demo duo": { n: 36720, sum: 33151.68459219784, abs: 34321.636428082595 },
	// demo push again before a hand target on a surface became the palm's place (engine-simple/touch.js) and a pose closed a gap of 1 to 3 frames (flow.js joinKeys: its right hand at frame 309); was sum 16449.702644092307 abs 17009.844451729332 with the join alone, sum 16429.33874137745 abs 16983.159023889762 with the palm's place alone, sum 16449.88866686383 abs 17009.564633036156 before both
	"demo push": { n: 18144, sum: 16429.15271860593, abs: 16983.43884258294 }, // was sum 16378.467786742383 abs 16937.96261878052 before two legs of a chain met at the slower leg's mean speed (gait.js travel)
	// chop again when a prop key starts where the key before has the prop on its frame (the falling trunk turns its full
	// 64 + 26 degrees; was sum 8220.211771645767, abs 8964.167562102726)
	// chop and bowl again when a hand takes a prop as it lies instead of moving it into the hand (were sum
	// 8219.719542958957, 24534.552170557406, abs 8963.675333415917, 35987.46752835132)
	// demo chop again before a hand target on a surface became the palm's place (engine-simple/touch.js); was sum 8257.597708256028 abs 9002.130805823701
	"demo chop": { n: 17787, sum: 8249.173604919395, abs: 8968.593513563204 },
	// bowl again for the same reason (each pin's slide starts from its full 90-degree tip; was sum 24536.379817133275,
	// abs 35988.71533513136)
	// demo bowl again before a hand target on a surface became the palm's place (engine-simple/touch.js); was sum 24617.408002774784 abs 36080.04581204089
	"demo bowl": { n: 22179, sum: 24597.226614478015, abs: 36072.04253699441 },
	"sit on it": { n: 4899, sum: 1930.868605705632, abs: 2084.0869309493337 }, // was sum 1932.92509540655 abs 2080.8489820194295 before legs.js (the same)
	"carry it": { n: 5184, sum: 1225.1086284971075, abs: 2709.0145076856197 },
	// push it again before a hand target on a surface became the palm's place (engine-simple/touch.js); was sum 628.3694382582709 abs 1962.236089662344
	"push it": { n: 5184, sum: 675.1231969635976, abs: 2011.4544537398376 },
};
const now = {};
for (const demo of DEMO_IDS) {
	const { default: spec } = await import(`../../src/lowvis/engine-simple/demos/${demo}.js`);
	now[`demo ${demo}`] = fingerprint(buildClip(spec).clip);
}
for (const name of Object.keys(CASES)) now[name] = fingerprint(built[name]);
if (PRINT) { console.log(JSON.stringify(now, null, 1)); process.exit(0); }
for (const [name, want] of Object.entries(BEFORE)) {
	const got = now[name];
	assert.ok(got, `${name}: built`);
	assert.equal(got.n, want.n, `${name}: same number of values`);
	assert.ok(Math.abs(got.sum - want.sum) < 1e-6 * want.n && Math.abs(got.abs - want.abs) < 1e-6 * want.n, `${name}: the same motion as before turned props (sum ${got.sum} vs ${want.sum}, abs ${got.abs} vs ${want.abs})`);
}
console.log(`ok without turn: ${Object.keys(BEFORE).length} scenes build as before turned props`);
console.log("PASS verify-prop-turn");
