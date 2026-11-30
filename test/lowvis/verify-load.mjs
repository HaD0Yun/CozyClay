// A prop's mass (scene `mass`, kilograms; engine-simple/load.js): without one nothing changes; a held one that no pose
// places is carried nearer the body as its moment rises and the body leans against it; the first pose after the take
// waits and starts slower; a load past what the body carries where a pose holds it and a lift too short for its rest
// are told (pi/load-rows.mjs); the reach assist lets go once the body travels (also without a mass).
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { serializeClip } from "../../src/lowvis/clip.js";
import { INDEX as J } from "../../src/lowvis/rig17.js";
import { measure } from "../../src/lowvis/pi/measure.mjs";
import { carries, dwellOf } from "../../src/lowvis/engine-simple/load.js";

const build = (spec, scene) => { const b = buildClip(structuredClone({ demo: "x", ...spec }), structuredClone(scene)); const parsed = JSON.parse(serializeClip(b.clip)); return { ...b, parsed, rows: measure(parsed, b.aux) }; };
const tracks = b => JSON.stringify({ c: b.parsed.characters, p: b.parsed.props });
const table = { id: "table", size: [1, 0.75, 0.6], at: [0, 0.375, 0.75] };
const box = mass => ({ id: "p", size: [0.4, 0.3, 0.3], at: [0, 0.9, 0.75], moves: true, ...(mass === undefined ? {} : { mass }) });
const scene = (mass, frames = 90, chars = [{ id: "a", at: [0, 0.1], heading: 0 }]) => ({ frames, characters: chars, props: [table, box(mass)] });
const both = { L: [0.23, 0, 0], R: [-0.23, 0, 0] };
const joint = (b, f, j) => b.parsed.characters[0].pos.slice((f * 17 + j) * 3, (f * 17 + j) * 3 + 3);
const prop = (b, f) => b.parsed.props.find(p => p.id === "p").pos.slice(f * 3, f * 3 + 3);
const flat = (a, c) => Math.hypot(a[0] - c[0], a[2] - c[2]);

// --- 1. without a mass (or with 0) the clip is the one of before; with one, an open carry comes nearer as it weighs more ---
{
	const spec = { a: [[0, "idle"], [6, "hold", { prop: "p", hand: "both", at: both, over: 14 }]] };
	const none = build(spec, scene()), zero = build(spec, scene(0)), light = build(spec, scene(0.1)), heavy = build(spec, scene(20));
	assert.equal(tracks(zero), tracks(none), "mass 0 is no mass");
	assert.equal(none.aux.mass, undefined, "no mass: no aux.mass");
	const far = b => flat(prop(b, 80), joint(b, 80, J.Hips));
	assert.ok(far(heavy) < far(light) - 0.05, `20 kg comes nearer than 0.1 kg: ${far(heavy).toFixed(3)} m vs ${far(light).toFixed(3)} m`);
	assert.ok(prop(heavy, 80)[1] > prop(none, 80)[1], "and up toward the elbows");
	const lean = heavy.aux.load.a[80];
	assert.ok(lean[0] === 20 && lean[2] < -1 && Math.abs(lean[2]) <= 10, `the body leans back against it, bounded: ${lean[2].toFixed(2)} deg`);
	assert.ok(lean.length === 6 && lean[5] <= lean[4], "the joint centre of mass is recorded before and after the shift");
	const told = heavy.rows.find(r => r.key === "load:p"), last = told ? Math.max(...told.inst.map(r => r.b)) : -1;
	assert.ok(last < 50, `carried near enough: told only while it is taken at arm's length, to f${last}`);
	console.log(`ok mass: 0 = none; 0.1 kg at ${far(light).toFixed(2)} m, 20 kg at ${far(heavy).toFixed(2)} m from the hips; lean ${lean[2].toFixed(1)} deg`);
}

// --- 2. where a pose places the hands, the engine does not move them: past what the body carries it is told ---
{
	const spec = { a: [[0, "idle"], [6, "hold", { prop: "p", hand: "both", at: both, over: 14 }], [30, "pose", { hands: [0.23, 0.35, 0.55], over: 14 }]] };
	const none = build(spec, scene()), heavy = build(spec, scene(20));
	// in the world: with the mass the reach assist puts the pelvis further back under it (low-reach.js), the wrists stay;
	// the prop lies at the palms (engine-simple/touch.js), whose place turns with the hold's hand turn there: within 30 mm
	assert.ok(Math.hypot(...prop(heavy, 80).map((v, k) => v - prop(none, 80)[k])) < 0.03, "the posed place stays");
	const row = heavy.rows.find(r => r.key === "load:p");
	assert.ok(row && row.who === "a" && /20 kg held [\d.]+ m from a's Hips line/.test(row.note), `the load row: ${row?.note}`);
	const d = flat(prop(heavy, row.frame), joint(heavy, row.frame, J.Hips));
	assert.ok(Math.abs(row.value - (20 - carries(1, d))) < 0.05, "its kilograms past what the body carries there, from the clip");
	assert.ok(!none.rows.some(r => r.key.startsWith("load:")), "no mass: no load row");
	console.log(`ok posed: ${row.note}`);
}

// --- 3. timing: the first pose after the take waits and starts slower; too few frames for the rest are told ---
{
	const spec = over => ({ a: [[0, "idle"], [6, "hold", { prop: "p", hand: "both", at: both, over: 12 }], [19, "pose", { hands: [0.23, 0.35, 0.3], over }]] });
	const rise = b => { const y0 = prop(b, 18)[1]; for (let f = 19; f < 60; f++) if (prop(b, f)[1] > y0 + 0.005) return f; return null; };
	const none = build(spec(16), scene()), heavy = build(spec(16), scene(20));
	assert.ok(rise(heavy) > rise(none), `20 kg rises later: f${rise(heavy)} vs f${rise(none)}`);
	assert.ok(dwellOf(20, 1) > dwellOf(0.1, 1) && dwellOf(50, 1) === dwellOf(23, 1), "the rest grows with the mass up to the most the body carries");
	const short = build(spec(6), scene(20)), row = short.rows.find(r => r.key === "lift:p");
	assert.ok(row && short.aux.lifts?.[0].want > short.aux.lifts[0].got, `too few frames: ${row?.note}`);
	assert.ok(!build(spec(6), scene()).rows.some(r => r.key.startsWith("lift:")), "no mass: no lift row");
	console.log(`ok timing: rises f${rise(none)} -> f${rise(heavy)}; ${row.note}`);
}

// --- 4. the reach assist lets go in a travel after a low take (no mass needed) ---
{
	const low = { frames: 130, characters: [{ id: "a", at: [0, 0.1], heading: 0 }], props: [{ id: "p", size: [0.4, 0.3, 0.3], at: [0, 0.15, 0.6], moves: true }] };
	const b = build({ a: [[0, "idle"], [6, "hold", { prop: "p", hand: "both", at: both, over: 16 }], [40, "walk", { to: [0, 1.8] }]] }, low);
	const bend = b.aux.assist.a.map(x => x[0] * 180 / Math.PI);
	assert.ok(bend[30] > 30 && Math.max(...bend.slice(80)) < 5, `hinged for the take (${bend[30].toFixed(0)} deg), let go in the walk (${Math.max(...bend.slice(80)).toFixed(1)} deg)`);
	assert.ok(prop(b, 100)[1] > 0.6, "and the box comes up with the hands");
	// the let-go eases in and out: the Hips' step between frames changes by no more than a walk's own does
	let acc = 0;
	for (let f = 31; f < 129; f++) acc = Math.max(acc, Math.hypot(...[0, 1, 2].map(k => joint(b, f + 1, J.Hips)[k] - 2 * joint(b, f, J.Hips)[k] + joint(b, f - 1, J.Hips)[k])));
	assert.ok(acc < 0.02, `the Hips' step changes by at most ${(acc * 1000).toFixed(1)} mm between frames while the assist lets go`);
	// the box is carried in front of the body, not in it: its centre its half depth and more ahead of the Hips, in the heading
	const ahead = prop(b, 100)[2] - joint(b, 100, J.Hips)[2];
	assert.ok(ahead > 0.15 + 0.05, `the box's centre is ${ahead.toFixed(3)} m ahead of the Hips in the walk`);
	console.log(`ok let go: hinge ${bend[30].toFixed(0)} deg at the take, under 5 deg from f80; the Hips' step changes ${(acc * 1000).toFixed(1)} mm at most; the box ${ahead.toFixed(2)} m ahead`);
}

// --- 5. past the most the body carries at all, the body does no more: the row tells the rest ---
{
	const spec = { a: [[0, "idle"], [6, "hold", { prop: "p", hand: "both", at: both, over: 14 }], [34, "pose", { hands: [0.23, 0.3, 0.5], over: 14 }]] };
	const a = build(spec, scene(60)), z = build(spec, scene(600)), kg = b => b.rows.find(r => r.key === "load:p").value;
	assert.equal(JSON.stringify(a.parsed.characters), JSON.stringify(z.parsed.characters), "60 kg and 600 kg: the same body");
	assert.ok(Math.abs(a.aux.load.a[80][2]) <= 0.17 * 180 / Math.PI + 1e-9 && kg(z) > kg(a) + 500, `the lean is bounded (${a.aux.load.a[80][2].toFixed(1)} deg) and the row tells the kilograms past (${kg(a).toFixed(0)}, ${kg(z).toFixed(0)})`);
	console.log(`ok bounded: 60 kg and 600 kg give the same body, lean ${a.aux.load.a[80][2].toFixed(1)} deg; told ${kg(a).toFixed(0)} and ${kg(z).toFixed(0)} kg past`);
}
console.log("PASS verify-load");
