#!/usr/bin/env node
// motion.fill's arguments, the Pose-mode placement keys, the compile stop rule and the fix defaults. The MotionBricks converters
// and the fill policy (src/motion3/bricks until now) are the scene kernel's (native/kernel cc-motion v3/bricks, cc-pose); their
// tests are the Rust tests there.
import { fillSource } from "../../src/commands/motion3-fill.js";
import { placementRows, samplePlacement } from "../../src/kernel/motion-kernel.js";
// the track key character.setIkKey takes for a placement ({ p: { x, y: rot, z } })
const placementTrackKey = ({ x, z, rot }) => ({ p: { x, y: rot, z } });

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const near = (a, b, tol) => (Array.isArray(a) ? a.every((v, i) => Math.abs(v - b[i]) <= tol) : Math.abs(a - b) <= tol);

// 3. motion.fill arguments: exactly one of spec or base, a known base (or the installed take's), 2+ authored key poses.
const refused = (run, code, words) => { try { run(); return false; } catch (error) { return error.code === code && words.test(error.message); } };
const two = { keys: [{ f: 0, set: {} }, { f: 20, set: {} }, { f: 9, set: {}, src: "fill" }] };
const none = () => undefined;
expect("fill args: spec and base together are refused", refused(() => fillSource({ spec: two, base: "spec-000000000000" }, none), "INVALID_ARGUMENT", /exactly one of spec or base/));
expect("fill args: neither is refused", refused(() => fillSource({}, none), "INVALID_ARGUMENT", /exactly one of spec or base/));
expect("fill args: an unknown base is refused", refused(() => fillSource({ base: "spec-0123456789ab" }, none), "INVALID_ARGUMENT", /not known/));
expect("fill args: one authored pose is refused (fill keys do not count)", refused(() => fillSource({ spec: { keys: [{ f: 0, set: {} }, { f: 5, set: {}, src: "fill" }] } }, none), "INVALID_ARGUMENT", /at least 2 authored key poses/));
const copy = fillSource({ spec: two }, none);
expect("fill args: a spec is taken as a copy", copy !== two && copy.keys.length === 3);
expect("fill args: base reads the spec store", fillSource({ base: "spec-0123456789ab" }, b => (b === "spec-0123456789ab" ? two : undefined)).keys.length === 3);

// 4. Pose-mode keys: placement interpolates (straight line, short way round).
const rows = placementRows([{ frame: 0, tracks: { placement: placementTrackKey({ x: 0, z: 0, rot: 170 }) } }, { frame: 100, tracks: { placement: placementTrackKey({ x: 3, z: -1, rot: -170 }), hips: { q: [{ x: 0, y: 0, z: 0, w: 1 }] } } }]);
const mid = samplePlacement(rows, 50);
expect("placement: mid frame is halfway, yaw turns the short way (170 -> -170 through 180)", near([mid.x, mid.z], [1.5, -0.5], 1e-9) && near(Math.abs(mid.rot), 180, 1e-9), JSON.stringify(mid));
expect("placement: holds before the first and after the last key", near(samplePlacement(rows, -5).x, 0, 0) && near(samplePlacement(rows, 400).x, 3, 0));
expect("placement: no keys, no placement", samplePlacement([], 10) === null);

// stop rule: noImprovementRounds counts compiles in a row that did not beat the best QA; a new spec starts over
{
	const { createRoundWatch } = await import("../../src/commands/motion3-rounds.js");
	const watch = createRoundWatch(), qa = problems => ({ problems });
	const seq = [watch("c", qa(10), true), watch("c", qa(8), false), watch("c", qa(9), false), watch("c", qa(8), false), watch("c", qa(5), false), watch("c", qa(7), true)];
	expect("rounds: 0 on the first and on every improvement, +1 per flat or worse round, reset by a new spec", JSON.stringify(seq) === "[0,0,1,2,0,0]", JSON.stringify(seq));
}

// fix.retime is on by default (deep research 4: POP -1.58 frames) and kept only when QA is no worse; fix: { retime: false } opts out
{
	const { fixOptions } = await import("../../src/motion3/fix/index.js");
	expect("fix: retime on by default, off with retime: false or fix: false", fixOptions(undefined).retime === true && fixOptions({}).retime === true && fixOptions({ retime: false }).retime === false && fixOptions(false).retime === false);
}

if (failures) { console.error(`${failures} failed`); process.exit(1); }
console.log("all passed");
