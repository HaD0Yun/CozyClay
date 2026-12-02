#!/usr/bin/env node
// #1471: a motion.compile refused at $.args.spec.use carries a repair (the exact field path, the accepted shape and one
// valid entry) and changes nothing, so an agent corrects the spec and sends it once more without a new user prompt;
// a refusal no reshaping of spec.use can fix carries no repair, and the agent stops. The shapes of spec.use with one
// reading (one entry not in a list, an entry keyed by its skill, f0 as a number string) compile as the list would, named
// in output.adjusted; before, a bare entry compiled with its skill silently dropped. Valid specs compile as before.
import { createStudioAppActions } from "../../src/commands/index.js";
import { SCENE_OBJECTS, CHARACTER } from "../motion3/fixtures/cup-scene.mjs";
import { compileSpec } from "../../src/motion3/pipeline.js";
import { skeletonFor } from "../../src/motion3/rigs/index.js";
import { expandUse } from "../../src/motion3/skills/index.js";
import { repairOfUse } from "../../src/motion3/use-shape.js";
import { refusalDetails } from "../../src/commands/motion3-compile.js";

let failures = 0;
const expect = (name, ok, detail = "") => { console.log(`${ok ? "PASS" : "FAIL"} ${name}${ok ? "" : ` — ${detail}`}`); if (!ok) failures += 1; };
const json = JSON.stringify;
const takes = new Map(), owner = { replace: (id, take) => takes.set(id, take), motionFor: id => takes.get(id) ?? null };
const ports = { state: () => ({ characters: [CHARACTER], objects: SCENE_OBJECTS, frameCount: 120 }), storeDomain: n => (n === "motion" ? owner : null) };
const registry = createStudioAppActions(ports);
const sk = skeletonFor(CHARACTER.model);
const calls = [];
const compile = (spec, install = true) => { calls.push(spec); return registry.run("motion.compile", { characterId: CHARACTER.id, install, spec }); };
const refusalOf = run => { try { run(); return null; } catch (error) { return error; } };

const base = { schema: "cozyclay.motion-spec.v1", fps: 24, frames: "auto" };
const stand = { skill: "standIdle", f0: 0, args: { at: [0, 0] } };
const walk = { skill: "walkTo", f0: 10, args: { to: [0, 0.8] } };
const valid = { ...base, use: [stand, walk] };

// 1. a malformed spec.use: a field-level repair, and no scene mutation
const noF0 = { ...base, use: [stand, { skill: "walkTo", args: { to: [0, 0.8] } }] };
const refused = refusalOf(() => compile(noF0));
const repair = refused?.details?.repair;
expect("a use entry without f0 is refused as INVALID_ARGUMENT at $.args.spec.use", refused?.code === "INVALID_ARGUMENT" && refused.details.path === "$.args.spec.use" && refused.details.rule === "spec", json(refused?.toJSON?.() ?? refused?.message));
expect("the refusal names the exact field, the accepted shape and one valid entry of that skill",
	repair?.path === "$.args.spec.use[1].f0" && /\{ skill: <skill name>, f0: <integer start frame, 0 or more>, args\?/.test(repair.shape) && repair.example?.skill === "walkTo" && Number.isInteger(repair.example.f0), json(repair));
expect("the message the agent reads says the same (field, shape, example, send once more)", /^use\[1\]\.f0 must be an integer frame, 0 or more/.test(refused?.message) && /\nrepair \$\.args\.spec\.use\[1\]\.f0: spec\.use is a list of/.test(refused?.message)
	&& /send the spec once more$/.test(refused?.message), refused?.message);
expect("a refused compile installs nothing", takes.size === 0, json([...takes.keys()]));
const example = repair?.example;
expect("the example entry compiles as it is", compileSpec({ ...base, use: [stand, example] }, { sk, scene: null }).used.length === 2, json(example));

// 2. the agent: one corrected request from the repair; an unrepairable refusal stops at once, no loop
const setAt = (spec, path, value) => {
	const steps = path.replace(/^\$\.args\.spec\.?/, "").match(/[A-Za-z0-9_]+|\[\d+\]/g).map(s => (s[0] === "[" ? Number(s.slice(1, -1)) : s));
	const out = structuredClone(spec);
	let at = out;
	for (const s of steps.slice(0, -1)) at = at[s];
	at[steps.at(-1)] = value;
	return out;
};
/** At most one retry, and only when the refusal carries a repair: the field it names takes the example's value. */
function agent(spec) {
	calls.length = 0;
	for (let attempt = 0; attempt < 2; attempt += 1) {
		const error = refusalOf(() => compile(spec));
		if (!error) return { ok: true, calls: calls.length, spec };
		const fix = error.details?.repair;
		if (!fix || attempt === 1) return { ok: false, calls: calls.length, message: error.message };
		const field = fix.path.match(/\.([A-Za-z0-9_]+)$/)?.[1];
		spec = setAt(spec, fix.path, field in fix.example ? fix.example[field] : fix.example);
	}
	return { ok: false, calls: calls.length };
}
const fixed = agent(noF0);
expect("refusal -> one corrected request -> a compiled, installed take", fixed.ok && fixed.calls === 2 && fixed.spec.use[1].f0 === example.f0 && takes.has(CHARACTER.id), json(fixed));
takes.clear();
const noSeat = agent({ ...base, use: [{ skill: "sitInSeat", f0: 0, args: { seat: "noSuchSeat" } }] });
expect("an unrepairable refusal (a seat the scene does not have) carries no repair: one call, a useful message, nothing installed",
	!noSeat.ok && noSeat.calls === 1 && /use\[0\] sitInSeat: args\.seat "noSuchSeat" is not a scene object/.test(noSeat.message) && takes.size === 0, json(noSeat));
const twice = agent({ ...base, use: [stand, { skill: "walkTo", f0: "soon", args: { to: [0, 0.8] } }, { skill: "walkTo", f0: -1, args: { to: [0, 1.6] } }] });
expect("a spec still refused after its one correction stops there (two calls, no loop)", !twice.ok && twice.calls === 2 && /use\[2\]\.f0/.test(twice.message), json(twice));

// 3. shapes of spec.use with one reading compile as the list would, named; others are refused with the repair, not dropped
const listed = compileSpec(valid, { sk, scene: null });
const bare = compileSpec({ ...base, frames: 40, use: stand }, { sk, scene: null }), bareListed = compileSpec({ ...base, frames: 40, use: [stand] }, { sk, scene: null });
expect("one entry sent bare compiles as [entry] (before: its skill was dropped)", json(bare.spec.use) === json([stand]) && bare.used.length === 1 && json(bare.out.keys) === json(bareListed.out.keys)
	&& bare.notes?.[0] === "corrected: spec.use { skill, ... } -> [{ skill, ... }]: spec.use is a list of entries", json(bare.notes));
const keyed = compileSpec({ ...base, use: [{ standIdle: { f0: 0, args: stand.args } }, { walkTo: { to: walk.args.to }, f0: "10" }] }, { sk, scene: null });
expect("entries keyed by their skill and a number-string f0 compile as the declared entries", json(keyed.spec.use) === json(valid.use) && json(keyed.out.keys) === json(listed.out.keys)
	&& keyed.notes.some(n => n.startsWith("corrected: use[1] { walkTo: {...} }")) && keyed.notes.includes('corrected: use[1].f0 "10" -> 10'), json(keyed.notes));
const map = refusalOf(() => compile({ ...base, use: { standIdle: { f0: 0, args: stand.args }, walkTo: { f0: 10, args: walk.args } } }));
expect("a map of several skills (order and timing are the agent's call) is refused with the repair, not guessed", map?.details?.repair?.path === "$.args.spec.use"
	&& /^spec\.use must be a list of \{ skill, f0, args\? \} entries/.test(map.message), map?.message);
expect("a saved take (lenient) with use in another shape still loads", expandUse({ ...base, frames: 10, use: { skill: "standIdle" } }, { sk, scene: null, lenient: true }).used.length === 0);

// 4. valid specs unchanged; the install choice and the registry's checks still decide
expect("a valid spec compiles with nothing adjusted and keeps its use as sent", listed.notes === undefined && json(listed.spec.use) === json(valid.use));
takes.clear();
const quiet = compile({ ...base, use: stand }, false);
expect("a corrected spec with install: false installs nothing", quiet.output.installed === false && takes.size === 0 && /corrected: spec\.use/.test(json(quiet.output.adjusted)), json({ installed: quiet.output.installed, adjusted: quiet.output.adjusted }));
expect("motion.compile asks no new exposure: its declaration is unchanged", registry.get("motion.compile").exposure === undefined || registry.get("motion.compile").exposure === "open");
const outside = refusalOf(() => registry.run("motion.compile", { characterId: CHARACTER.id, spec: { ...base, use: stand }, bogus: 1 }));
expect("an argument outside the declared input is still refused before any correction", outside?.code === "INVALID_ARGUMENT" && takes.size === 0, outside?.message);

// 5. the repair survives the worker boundary (a message only) and is null for any other refusal
const message = refused?.message ?? "";
expect("refusalDetails reads the repair back from the message alone", json(refusalDetails(`MOTION_SPEC_INVALID: ${message}`).repair) === json(repair) && refusalDetails(`MOTION_SPEC_INVALID: ${message}`).path === "$.args.spec.use");
expect("no repair for a refusal of another field", repairOfUse("spec.frames must be an integer 1..20000") === null && refusalDetails("keys[2].f must be ...").repair === undefined);

console.log(failures ? `\n${failures} check(s) failed` : "\nall use-repair checks passed");
process.exit(failures ? 1 : 0);
