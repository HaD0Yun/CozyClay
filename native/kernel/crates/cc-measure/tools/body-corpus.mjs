// The body lane's ground truth beyond fixtures-human: many motions made by rule (no model run), compiled by the real
// lowvis engine in Node and installed as the Studio installs them, each with what today's JavaScript places and tells
// of the bodies, for the kernel to be compared with (examples/body_corpus.rs).
//   node native/kernel/crates/cc-measure/tools/body-corpus.mjs <out dir> [count=240] [seed=24]
// Per motion it writes
//   m-NNNN.cclayproject   the project after the install (fixtures-human/generate.mjs: the same editor actions, the same
//                         Studio record makers, the cube look)
//   m-NNNN.js.json        { bodies: [{ id, size, frames: [{ frame, joints, quats, parts, lowestFootY, lowestJointY }] }]
//                           (every 2nd frame and the last, from the CLIP the engine made: joints and turns, the look's
//                           drawn parts by bodyParts, the lowest points as measure.mjs:65, :75-76 reads them),
//                           agent (bin/agent/motion-facts.mjs factsOf), travel (src/lowvis/pi/measure.mjs travel),
//                           inside (src/lowvis/pi/inside.mjs insideRows), contacts (src/lowvis/studio/contacts.js
//                           contactsOf(clip, null, look): what the clip's geometry alone shows), rows (footLow, jointLow),
//                           ids (writer id -> cast row id, prop id -> object id), spec, scene }
// The motions: a seeded generator writes a scene (0 to 3 plain boxes on the floor, one or two figures, a box that may be
// carried) and a spec of the engine's verbs (walk, run, turn, idle, pose with hand targets, lean and bow, sit on a box
// and stand, kneel and stand, carry), with frames and numbers drawn at random. A spec the engine refuses is counted
// and skipped; nothing is tuned to a result.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

Date.now = () => 0;
process.env.COZYCLAY_FIGURE = "cube";
const root = new URL("../../../../../", import.meta.url);
const imp = path => import(new URL(path, root).href);
const { buildClip, expandRepeats } = await imp("src/lowvis/engine-simple/engine.js");
const { resolveParts, withFigure } = await imp("src/lowvis/engine-simple/parts.js");
const { resolveFloor } = await imp("src/lowvis/engine-simple/floor-place.js");
const { serializeClip, validateClip } = await imp("src/lowvis/clip.js");
const { INDEX, qRotate } = await imp("src/lowvis/rig17.js");
const { installClip } = await imp("src/lowvis/studio/install.js");
const { studioScene } = await imp("src/lowvis/studio/scene.js");
const { figureOf, lookBody, bodyScale } = await imp("src/lowvis/studio/figure.js");
const { contactsOf } = await imp("src/lowvis/studio/contacts.js");
const { bodyParts } = await imp("src/lowvis/engine-simple/body-parts.js");
const { TOE, SOLE } = await imp("src/lowvis/engine-simple/solve.js");
const { measure, travel } = await imp("src/lowvis/pi/measure.mjs");
const { insideRows } = await imp("src/lowvis/pi/inside.mjs");
const { factsOf } = await imp("bin/agent/motion-facts.mjs");
const { createSculptObject, updateSceneObject } = await imp("src/scene-objects.js");
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await imp("src/scenes.js");
const { createProjectDocument, readProjectDocument } = await imp("src/project.js");
const { createShotAuthoringDocument } = await imp("src/shot-authoring.js");
const { lookForForm } = await imp("src/scene-form.js");
const { skeletonFor } = await imp("native/kernel/crates/cc-motion/rigs/index.js");
const { decodeRawTrack } = await imp("src/motion-v4/track/codec.js");
const { placedTake } = await imp("src/motion-v4/track/literal.js");
const { takeSource, normalizeTakeSource } = await imp("src/domains/motion/take-source.js");

const [out = "", countArg = "240", seedArg = "24"] = process.argv.slice(2);
if (!out) { console.error("usage: body-corpus.mjs <out dir> [count] [seed]"); process.exit(2); }
mkdirSync(out, { recursive: true });
const LOOK = figureOf(), BODY = lookBody(LOOK), r6 = v => Math.round(v * 1e6) / 1e6;

// ---- the Studio's editor actions on plain records (fixtures-human/generate.mjs editor(), the same branches) ------
function editor(state, form) {
	let takes = 0;
	const fail = message => { throw new Error(message); };
	return (action, args) => {
		if (action === "object.sculpt" && args.id === undefined) {
			const made = createSculptObject({ recipe: args.recipe, name: args.name }, state.objects, args.placement);
			if (made.error) fail(`${args.name}: ${made.error}`);
			const row = { ...updateSceneObject([made.object], made.object.id, { ...(args.placement ?? {}), name: args.name })[0], ...(args.made ? { made: { by: "agent", ...args.made } } : {}) };
			state.objects = [...state.objects, row];
			return { affectedIds: [row.id], authored: true };
		}
		if (action === "object.update") { state.objects = updateSceneObject(state.objects, args.id, args.patch); return { affectedIds: [args.id], authored: true }; }
		if (action === "character.add") {
			const value = { ...args.character };
			if (!Object.hasOwn(value, "look")) value.look = lookForForm(form);
			state.characters = [...state.characters, createCharacterEntry(value, state.characters.length)];
			return { affectedIds: [value.id], authored: true };
		}
		if (action === "character.update") { state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, ...args.patch }, i) : row)); return { affectedIds: [args.characterId], authored: true }; }
		if (action === "character.clearWaypoints") { state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, layer: { ...row.layer, waypoints: [] } }, i) : row)); return { affectedIds: [args.characterId], authored: true }; }
		if (action === "motion.v4.install") {
			const character = state.characters.find(row => row.id === args.characterId) ?? fail(`no character ${args.characterId}`);
			const sk = skeletonFor(character.model), encoded = args.raw, of = Number.isFinite(encoded?.scale) ? encoded.scale : 1;
			if (Math.abs(bodyScale(character) - of) > 1e-6) fail(`the take is of scale ${of}, the character stands ${bodyScale(character)}`);
			const raw = decodeRawTrack(encoded, sk), F = raw.frameCount, placement = { position: [character.x ?? 0, character.y ?? 0, character.z ?? 0], yaw: character.rot ?? 0 };
			const spec = { schema: "cozyclay.motion-spec.v1", fps: 24, frames: F, ...(args.label ? { label: args.label } : {}), raw: encoded, ...(args.lowvis ? { lowvis: structuredClone(args.lowvis) } : {}) };
			const take = { ...placedTake(raw, placement, { spec, prompt: args.label ?? "v4 raw take" }), frames: F };
			const saved = normalizeTakeSource({ ...takeSource(take, state.objects), takeId: `take-0-${++takes}` }) ?? fail("the take source does not normalize");
			state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, motionTake: saved }, i) : row));
			state.frameCount = Math.max(state.frameCount, F);
			return { affectedIds: [args.characterId], authored: true };
		}
		return fail(`the editor action ${action} is not written here`);
	};
}

// ---- a seeded generator of scenes and specs ----------------------------------------------------------------------
function rng(seed) { let a = seed >>> 0; return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
const r2 = v => Math.round(v * 100) / 100;

function motionOf(rand, n) {
	const pick = list => list[Math.floor(rand() * list.length)], between = (a, b) => a + (b - a) * rand();
	const frames = 24 * Math.round(between(3, 10)), set = [], cast = [], chars = [], props = [], spec = {};
	const boxes = Math.floor(rand() * 4);
	for (let i = 0; i < boxes; i++) {
		const kind = pick(["bench", "post", "crate", "wall", "low"]);
		const size = { bench: [between(0.8, 1.6), between(0.38, 0.52), between(0.35, 0.5)], post: [between(0.1, 0.3), between(0.8, 2), between(0.1, 0.3)], crate: [between(0.3, 0.6), between(0.3, 0.6), between(0.3, 0.6)], wall: [between(1.5, 3), between(1.8, 2.6), between(0.1, 0.2)], low: [between(0.6, 1.2), between(0.05, 0.2), between(0.6, 1.2)] }[kind].map(r2);
		const at = [r2(between(-2, 2)), 0, r2(between(-2, 2))], turn = Math.round(between(-90, 90));
		set.push({ name: `${kind}${i}`, size, at, turn });
		props.push({ id: `${kind}${i}`, size, at: [at[0], size[1] / 2, at[2]], ...(turn ? { turn } : {}) });
	}
	const carryBox = rand() < 0.3 ? { id: "block", size: [0.3, 0.2, 0.2].map(v => r2(v * between(0.8, 1.2))), at: [r2(between(-1, 1)), 0, r2(between(-1, 1))], moves: true } : null;
	if (carryBox) { carryBox.at[1] = r2(carryBox.size[1] / 2); props.push(carryBox); }
	const people = rand() < 0.35 ? 2 : 1;
	for (let p = 0; p < people; p++) {
		const at = [r2(between(-2.5, 2.5)), r2(between(-2.5, 2.5))], heading = Math.round(between(-180, 180)), added = p === 1 && rand() < 0.5;
		const scale = p === 0 ? 1 : r2(between(0.8, 1.1));
		const id = added ? "b" : `char_h${p + 1}`;
		if (!added) cast.push({ id: `char-h${p + 1}`, x: at[0], z: at[1], rot: heading, scale });
		chars.push({ id, at, heading, ...(scale === 1 ? {} : { scale }), ...(added && rand() < 0.5 ? { tint: "#8fa8c2" } : {}) });
		const acts = [], seats = props.filter(q => q.id.startsWith("bench") || q.id.startsWith("crate") || q.id.startsWith("low"));
		let f = 0, posture = "stand";
		if (rand() < 0.5) acts.push([0, "idle"]);
		while (f < frames - 24) {
			const verb = posture !== "stand" ? "stand" : pick(["walk", "walk", "run", "turn", "pose", "pose", "lean", "sit", "sit", "kneel", "carry", "carry", "idle"]);
			// half the walks end at or past a box of the set, so bodies meet the set (and some go through it)
			const near = props.length && rand() < 0.5 ? pick(props) : null, to = near ? [r2(near.at[0] + between(-0.6, 0.6)), r2(near.at[2] + between(-0.6, 0.6))] : [r2(between(-2.5, 2.5)), r2(between(-2.5, 2.5))];
			if (verb === "walk" || verb === "run") acts.push([f, verb, { to, ...(rand() < 0.4 ? { heading: Math.round(between(-180, 180)) } : {}) }]);
			else if (verb === "turn") acts.push([f, "turn", { heading: Math.round(between(-180, 180)) }]);
			else if (verb === "pose") acts.push([f, "pose", { [pick(["R", "L"])]: rand() < 0.2 ? "rest" : [r2(between(-0.5, 0.5)), r2(between(-0.2, 0.7)), r2(between(0.1, 0.6))], over: Math.round(between(6, 24)) }]);
			else if (verb === "lean") acts.push([f, "pose", { lean: Math.round(between(-20, 30)), bow: Math.round(between(0, 40)), over: Math.round(between(8, 24)) }]);
			else if (verb === "sit" && seats.length) { acts.push([f, "sit", { on: pick(seats).id }]); posture = "sit"; }
			else if (verb === "kneel") { acts.push([f, "kneel", { over: Math.round(between(12, 30)) }]); posture = "kneel"; }
			else if (verb === "stand") { acts.push([f, "stand", { over: Math.round(between(12, 30)) }]); posture = "stand"; }
			else if (verb === "carry" && carryBox && p === 0) acts.push([f, "carry", { prop: "block", at: [0, r2(between(0, 0.3)), r2(between(0.2, 0.4))], over: Math.round(between(12, 24)) }]);
			else acts.push([f, "idle"]);
			f += Math.round(between(20, 60));
		}
		spec[id] = acts;
	}
	return { name: `m-${String(n).padStart(4, "0")}`, frames, set, cast, scene: { frames, characters: chars, props }, spec };
}

// ---- one motion: build, compile, install, measure ----------------------------------------------------------------
async function build({ name, frames, set, cast, scene, spec }) {
	const state = { objects: [], characters: [], frameCount: frames }, run = editor(state, "human");
	for (const t of set) run("object.sculpt", { name: t.name, placement: { x: t.at[0], y: t.at[1], z: t.at[2], rot: t.turn ?? 0 }, recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: t.size, position: [0, t.size[1] / 2, 0] }] } });
	for (const c of cast) run("character.add", { character: { model: "x-bot-tpose", ...c } });
	const before = { characters: state.characters, objects: state.objects, document: { activeSceneId: "scene-h1", scenes: [] }, figure: LOOK };
	const studio = studioScene(before, { turn: true, tops: false, body: true, kinds: true });
	const figured = withFigure(structuredClone(scene), spec, LOOK), world = { ...figured, characters: figured.characters.map(c => ({ ...c, scale: (c.scale ?? 1) * BODY })) };
	const built = buildClip(structuredClone({ ...spec, demo: name }), world), clip = JSON.parse(serializeClip(built.clip)), valid = validateClip(clip);
	if (!valid.ok) throw new Error(`the clip is not valid: ${valid.errors.join("; ")}`);
	const ids = studio.ids;
	const installed = await installClip(clip, (action, args) => run(action, args), { label: name, existing: { ...ids, attachedBefore: null }, turn: true, body: BODY, source: { name: `agent-${name}`, scene, spec, given: Object.fromEntries(Object.entries(ids.props).map(([id, p]) => [p.id, id])) } });
	if (!installed.ok) throw new Error("the install stopped");
	const stage = createSceneStage({ characters: state.characters, figureBody: BODY });
	const one = { ...createScene("SCENE 01"), id: "scene-h1", objects: state.objects, shotDocument: createShotAuthoringDocument({ shots: [], frameCount: state.frameCount }), stage };
	const made = createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: one.id, scenes: [one] }, workspaceLayout: null, name, form: "human", savedAt: 1757000000000 });
	const text = JSON.stringify(made, null, 2);
	if (!readProjectDocument(text).ok) throw new Error("the Studio's reader refuses it");

	const F = clip.frameCount, sample = [...new Set([...Array.from({ length: Math.ceil(F / 2) }, (_, i) => i * 2), F - 1])];
	const asBuilt = resolveFloor(resolveParts(expandRepeats(spec, F).spec, world), world);
	const studioIdOf = id => ids.characters[id] ?? installed.characterIds.find(c => c === `lowvis-${id}`) ?? null;
	const parts = bodyParts(LOOK);
	const bodies = clip.characters.map(c => {
		const s = c.scale ?? 1, at = (f, j) => c.pos.slice((f * 17 + j) * 3, (f * 17 + j) * 3 + 3), turn = (f, j) => c.quat.slice((f * 17 + j) * 4, (f * 17 + j) * 4 + 4);
		return { id: studioIdOf(c.id), writerId: c.id, size: s, frames: sample.map(f => {
			const feet = ["LeftFoot", "RightFoot"].map(n => Math.min(...[TOE, SOLE].map(o => at(f, INDEX[n])[1] + qRotate(turn(f, INDEX[n]), o)[1] * s)));
			return { frame: f, joints: Array.from({ length: 17 }, (_, j) => at(f, j).map(r6)), quats: Array.from({ length: 17 }, (_, j) => turn(f, j).map(r6)), lowestJointY: r6(Math.min(...Array.from({ length: 17 }, (_, j) => at(f, j)[1]))), lowestFootY: r6(Math.min(...feet)),
				parts: parts.map(p => { const d = qRotate(turn(f, p.joint), p.c.map(v => v * s)), a = at(f, p.joint); return { name: p.name, centre: [a[0] + d[0], a[1] + d[1], a[2] + d[2]].map(r6), half: p.h.map(v => r6(v * s)) }; }) };
		}) };
	});
	const rows = measure(clip, built.aux, { stretch: valid.stretch, spec: asBuilt }).filter(r => r.key === "footLow" || r.key === "jointLow").map(r => ({ key: r.key, value: r6(r.value), frame: r.frame, who: r.who, note: r.note }));
	const inside = insideRows(clip, built.aux, { def: world, spec: asBuilt, look: LOOK }).map(e => ({ who: e.who ?? null, part: e.part, prop: e.prop, valueMm: r6(e.value), limitMm: r6(e.limit), frame: e.frame, frames: e.frames, first: e.first, last: e.last }));
	const contacts = [...contactsOf(clip, null, LOOK)].map(([prop, list]) => ({ prop, rows: list.map(r => ({ who: r.who, part: r.part, from: r.from, to: r.to, at: r.at, frames: r.frames.length })) }));
	const agentIds = Object.fromEntries(clip.characters.map(c => [c.id, studioIdOf(c.id)]));
	const facts = {
		frames: F, look: LOOK, ids: { characters: agentIds, props: installed.placed }, spec, scene,
		agent: factsOf({ clip, spec, told: [], ids: agentIds }),
		travel: travel(clip, built.aux, asBuilt).map(t => ({ who: t.who, a: t.a, b: t.b, verb: t.verb, distance: r6(t.distance), seconds: r6(t.seconds), speed: r6(t.speed) })),
		rows, inside, contacts, bodies,
	};
	return { text, facts };
}

const count = Number(countArg), rand = rng(Number(seedArg));
let made = 0, refused = 0, n = 0;
const reasons = new Map();
while (made < count && n < count * 4) {
	const motion = motionOf(rand, n++);
	try {
		const { text, facts } = await build(motion);
		writeFileSync(join(out, `${motion.name}.cclayproject`), `${text}\n`);
		writeFileSync(join(out, `${motion.name}.js.json`), `${JSON.stringify(facts)}\n`);
		made++;
	} catch (error) {
		refused++;
		const why = String(error.message).replace(/[0-9.-]+/g, "#").slice(0, 90);
		reasons.set(why, (reasons.get(why) ?? 0) + 1);
	}
}
console.log(`${made} motions written to ${out}; ${refused} specs refused by the engine or the install`);
for (const [why, k] of [...reasons].sort((a, b) => b[1] - a[1]).slice(0, 8)) console.log(`  ${k} x ${why}`);
