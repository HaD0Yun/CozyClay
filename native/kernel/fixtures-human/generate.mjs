// Makes the kernel's human-project fixtures from the base's own JavaScript, in Node (no browser, no model run):
//   node native/kernel/fixtures-human/generate.mjs      (from the repository root, node_modules installed)
// For every case below it writes
//   <name>.cclayproject   the project document after the motion was installed
//   <name>.before.cclayproject   the same project before the motion (what the motion's scene is read from)
//   <name>.motion.json    the scene and spec handed to the engine (written by hand in the engine's spec language)
//   <name>.facts.json     what today's JavaScript computes of the installed bodies (README.md says which code)
// and once
//   ../crates/cc-body/data/body-data.json   the rig and look tables cc-body embeds, read from the base's own files
// Ids, takeIds and savedAt come from a fixed clock, so a second run writes the same bytes.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

Date.now = () => 0; // stable-items.js and scenes.js stamp ids with the clock
process.env.COZYCLAY_FIGURE = "cube"; // the look the measuring runs use (figure.js: also the default)
const { buildClip, expandRepeats } = await import("../../../src/lowvis/engine-simple/engine.js");
const { resolveParts, withFigure } = await import("../../../src/lowvis/engine-simple/parts.js");
const { resolveFloor } = await import("../../../src/lowvis/engine-simple/floor-place.js");
const { serializeClip, validateClip } = await import("../../../src/lowvis/clip.js");
const { JOINTS, PARENT, REST, TIPS, INDEX, qMul, qRotate } = await import("../../../src/lowvis/rig17.js");
const { installClip } = await import("../../../src/lowvis/studio/install.js");
const { studioScene } = await import("../../../src/lowvis/studio/scene.js");
const { figureOf, lookBody, bodyScale, scaleOf, standingHeight } = await import("../../../src/lowvis/studio/figure.js");
const { contactsOf, contactLine } = await import("../../../src/lowvis/studio/contacts.js");
const { bodyParts, bodyLook } = await import("../../../src/lowvis/engine-simple/body-parts.js");
const { LOOK_SOLIDS } = await import("../../../src/lowvis/looks/solids.js");
const { TOE, SOLE } = await import("../../../src/lowvis/engine-simple/solve.js");
const { measure, travel } = await import("../../../src/lowvis/pi/measure.mjs");
const { insideRows, LIMIT: INSIDE_LIMIT } = await import("../../../src/lowvis/pi/inside.mjs");
const { factsOf } = await import("../../../bin/agent/motion-facts.mjs");
const { createSculptObject, updateSceneObject } = await import("../../../src/scene-objects.js");
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await import("../../../src/scenes.js");
const { createProjectDocument, readProjectDocument } = await import("../../../src/project.js");
const { createShotAuthoringDocument } = await import("../../../src/shot-authoring.js");
const { lookForForm } = await import("../../../src/scene-form.js");
const { skeletonFor } = await import("../../../native/kernel/crates/cc-motion/rigs/index.js");
const { decodeRawTrack } = await import("../../../src/motion-v4/track/codec.js");
const { placedTake } = await import("../../../src/motion-v4/track/literal.js");
const { takeSource, normalizeTakeSource } = await import("../../../src/domains/motion/take-source.js");
const xBot = (await import("../../../native/kernel/crates/cc-motion/rigs/x-bot-tpose.json", { with: { type: "json" } })).default;

const here = dirname(fileURLToPath(import.meta.url));
const LOOK = figureOf(), BODY = lookBody(LOOK), FPS = 24, DEG = Math.PI / 180;
const r5 = v => Math.round(v * 1e5) / 1e5, r3 = v => Math.round(v * 1000) / 1000;
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

// ---- the Studio's editor actions that src/lowvis/studio/install.js runs, on plain records --------------------------
// Each branch calls the function the Studio's command calls (named beside it). An action this file does not write
// throws: a fixture never holds a record made by guessing.
function editor(state, form) {
	let takes = 0;
	const object = id => state.objects.find(row => row.id === id) ?? fail(`no object ${id}`);
	const fail = message => { throw new Error(`fixtures-human: ${message}`); };
	return (action, args) => {
		if (action === "object.sculpt" && args.id === undefined) {
			// src/commands/object-sculpt.js:86-90: createSculptObject, updateSceneObject, the made mark (src/object-made.js madeArgs)
			const made = createSculptObject({ recipe: args.recipe, name: args.name }, state.objects, args.placement);
			if (made.error) fail(`${args.name}: ${made.error}`);
			const row = { ...updateSceneObject([made.object], made.object.id, { ...(args.placement ?? {}), name: args.name })[0], ...(args.made ? { made: { by: "agent", ...args.made } } : {}) };
			state.objects = [...state.objects, row];
			return { affectedIds: [row.id], authored: true };
		}
		if (action === "object.update") { object(args.id); state.objects = updateSceneObject(state.objects, args.id, args.patch); return { affectedIds: [args.id], authored: true }; }
		if (action === "character.add") {
			// src/commands/cast.js:87-99: the model given, the look of the project's form, createCharacterEntry
			const value = { ...args.character };
			if (!Object.hasOwn(value, "look")) value.look = lookForForm(form);
			state.characters = [...state.characters, createCharacterEntry(value, state.characters.length)];
			return { affectedIds: [value.id], authored: true };
		}
		if (action === "character.update") { state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, ...args.patch }, i) : row)); return { affectedIds: [args.characterId], authored: true }; }
		if (action === "character.clearWaypoints") { state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, layer: { ...row.layer, waypoints: [] } }, i) : row)); return { affectedIds: [args.characterId], authored: true }; }
		if (action === "motion.v4.install") {
			// src/motion-v4/editor/install-action.js:31-44, then what a save writes of the take (src/domains/motion.js:59-64
			// snapshotTake -> take-source.js takeSource; src/document-mirrors.js:34 savedTakeSource; scenes.js:172 normalizeTakeSource)
			const character = state.characters.find(row => row.id === args.characterId) ?? fail(`no character ${args.characterId}`);
			const sk = skeletonFor(character.model), encoded = args.raw, of = Number.isFinite(encoded?.scale) ? encoded.scale : 1;
			if (Math.abs(bodyScale(character) - of) > 1e-6) fail(`the take is of scale ${of}, the character stands ${bodyScale(character)}`);
			const raw = decodeRawTrack(encoded, sk), F = raw.frameCount, placement = { position: [character.x ?? 0, character.y ?? 0, character.z ?? 0], yaw: character.rot ?? 0 };
			const spec = { schema: "cozyclay.motion-spec.v1", fps: 24, frames: F, ...(args.label ? { label: args.label } : {}), raw: encoded, ...(args.lowvis ? { lowvis: structuredClone(args.lowvis) } : {}) };
			const take = { ...placedTake(raw, placement, { spec, prompt: args.label ?? "v4 raw take" }), frames: F };
			const saved = normalizeTakeSource({ ...takeSource(take, state.objects), takeId: `take-0-${++takes}` }) ?? fail("the take source does not normalize");
			state.characters = state.characters.map((row, i) => (row.id === args.characterId ? createCharacterEntry({ ...row, motionTake: saved }, i) : row));
			state.frameCount = Math.max(state.frameCount, F); // src/domains/cast.js:688-694 syncTimeline: the timeline grows to the take, never shrinks
			return { affectedIds: [args.characterId], authored: true };
		}
		return fail(`the editor action ${action} is not written here (object.add, object.attach, object.detach, object.remove, character.remove)`);
	};
}

// ---- the reference of what cc-body computes: joints from the DOCUMENT, not from the clip ---------------------------
const BONES = xBot.bones, B = BONES.length, CM = 0.01;
const qNorm = q => { const l = Math.hypot(...q) || 1; return q.map(v => v / l); };
const yawQuat = deg => [0, Math.sin(deg * DEG / 2), 0, Math.cos(deg * DEG / 2)];
/**
 * The world place of the 65 bones of a cast row at frame f, read from its saved take alone: the encoded raw track at
 * motionTake.spec.raw (world frame as installed: rot = 65 local quaternions per frame, the Hips one its world turn; hips
 * = the Hips joint's world place divided by the track's scale), carried from the placement the take was installed at
 * (motionTake.placement) to where the row stands now (x, y, z, rot): the Studio's rig root holds the row's placement
 * and the take is in that root's frame (src/motion3/playback.js:1-4, src/motion-v4/track/literal.js:56-73).
 */
function documentJoints(row, f) {
	const take = row.motionTake, raw = decodeRawTrack(take.spec.raw, skeletonFor(take.rig)), s = raw.scale ?? 1, k = Math.min(f, raw.frameCount - 1);
	const was = take.placement, turn = yawQuat((row.rot ?? 0) - was.yaw), from = was.position, to = [row.x ?? 0, row.y ?? 0, row.z ?? 0];
	const carry = p => { const d = qRotate(turn, sub(p, from)); return [to[0] + d[0], to[1] + d[1], to[2] + d[2]]; };
	const world = [], pos = [];
	for (let b = 0; b < B; b++) {
		const bone = BONES[b], local = qNorm(Array.from(raw.rot.subarray((k * B + b) * 4, (k * B + b) * 4 + 4)));
		if (bone.parent < 0) { world[b] = local; pos[b] = [raw.hips[k * 3] * s, raw.hips[k * 3 + 1] * s, raw.hips[k * 3 + 2] * s]; continue; }
		world[b] = qMul(world[bone.parent], local);
		const o = qRotate(world[bone.parent], bone.localPos.map(v => v * CM * s));
		pos[b] = [pos[bone.parent][0] + o[0], pos[bone.parent][1] + o[1], pos[bone.parent][2] + o[2]];
	}
	// a joint of the 17 is the bone of its name; its turn from rest is the bone's world turn over its bind world turn
	const conj = q => [-q[0], -q[1], -q[2], q[3]];
	return JOINTS.map(name => { const b = BONES.findIndex(bone => bone.name === name); return { pos: carry(pos[b]), quat: qMul(turn, qMul(world[b], conj(BONES[b].worldQuat))) }; });
}

// ---- one case ----------------------------------------------------------------------------------------------------
/** set: [{ name, size: [w, h, d], at: [x, y, z] (the middle of its underside), turn? }] built before the motion as
 *  object.sculpt builds a one-box thing; scene: the motion's scene (props that are set objects are named by their
 *  name); spec: the engine's spec; after(state): edits made after the install. */
async function build({ name, form = "human", frames, set = [], cast = [], scene, spec, shots = [], after = null }) {
	const state = { objects: [], characters: [], frameCount: frames }, run = editor(state, form);
	for (const t of set) run("object.sculpt", { name: t.name, placement: { x: t.at[0], y: t.at[1], z: t.at[2], rot: t.turn ?? 0 }, recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: t.size, position: [0, t.size[1] / 2, 0], ...(t.color ? { color: t.color } : {}) }] } });
	for (const c of cast) run("character.add", { character: { model: "x-bot-tpose", ...c } });
	const project = () => {
		const stage = createSceneStage({ characters: state.characters, figureBody: BODY }); // the rows are of this look's body already (scenes.js:262-267)
		const shotDocument = createShotAuthoringDocument({ shots, frameCount: state.frameCount });
		const one = { ...createScene("SCENE 01"), id: "scene-h1", objects: state.objects, shotDocument, stage };
		const made = createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: one.id, scenes: [one] }, workspaceLayout: null, name, form, savedAt: 1757000000000 });
		const text = JSON.stringify(made, null, 2), read = readProjectDocument(text);
		if (!read.ok) throw new Error(`${name}: the Studio's reader refuses it: ${read.reason}`);
		return { made, text };
	};
	const before = project();
	if (!scene) return { before, after: before, motion: null, facts: null };

	// the scene as the motion flow reads it (bin/agent/motion-run.mjs:147): describe = the cast rows and object rows
	const describe = { characters: state.characters, objects: state.objects, document: before.made.scenes, figure: LOOK };
	const studio = studioScene(describe, { turn: true, tops: false, body: true, kinds: true });
	// the engine's own sizes (src/lowvis/pi/compile-tool.mjs:68,111 inWorld, withFigure): a body's scale times the look's body
	const figured = withFigure(structuredClone(scene), spec, LOOK), world = { ...figured, characters: figured.characters.map(c => ({ ...c, scale: (c.scale ?? 1) * BODY })) };
	const built = buildClip(structuredClone({ ...spec, demo: name }), world), clip = JSON.parse(serializeClip(built.clip)), valid = validateClip(clip);
	if (!valid.ok) throw new Error(`${name}: the clip is not valid: ${valid.errors.join("; ")}`);
	const ids = studio.ids;
	const done = [];
	const installed = await installClip(clip, (action, args) => { const receipt = run(action, args); done.push(action); return receipt; }, { label: name, existing: { ...ids, attachedBefore: null }, turn: true, body: BODY, source: { name: `agent-fixture-${name}`, scene, spec, given: Object.fromEntries(Object.entries(ids.props).map(([id, p]) => [p.id, id])) } });
	if (!installed.ok) throw new Error(`${name}: the install stopped`);
	if (after) after(state, run);
	const out = project();

	// ---- what today's JavaScript computes -----------------------------------------------------------------------
	const F = clip.frameCount, sample = [...new Set([...Array.from({ length: Math.ceil(F / 12) }, (_, i) => i * 12), F - 1])];
	const asBuilt = resolveFloor(resolveParts(expandRepeats(spec, F).spec, world), world);
	const rows = measure(clip, built.aux, { stretch: valid.stretch, inside: { def: world, spec: asBuilt, look: LOOK, bodies: true }, spec: asBuilt });
	const row = r => ({ key: r.key, label: r.label, value: r5(r.value), unit: r.unit, ...(r.frame === undefined ? {} : { frame: r.frame }), ...(r.who ? { who: r.who } : {}), ...(r.prop ? { prop: r.prop } : {}), ...(r.note ? { note: r.note } : {}), ...(r.spike === undefined ? {} : { spike: r.spike }) });
	const studioIdOf = id => ids.characters[id] ?? installed.characterIds.find(c => c === `lowvis-${id}`) ?? null;
	const parts = bodyParts(LOOK);
	const bodies = clip.characters.map(c => {
		const studioId = studioIdOf(c.id), cast = state.characters.find(r => r.id === studioId), s = c.scale ?? 1;
		const at = (f, j) => c.pos.slice((f * 17 + j) * 3, (f * 17 + j) * 3 + 3), turn = (f, j) => c.quat.slice((f * 17 + j) * 4, (f * 17 + j) * 4 + 4);
		let worst = 0;
		const frames = sample.map(f => {
			const fromDoc = documentJoints(cast, f);
			for (let j = 0; j < 17; j++) worst = Math.max(worst, Math.hypot(...sub(fromDoc[j].pos, at(f, j))));
			// measure.mjs:65 (lowest joint) and :75-76 (the toe tip and the sole of each foot)
			const feet = ["LeftFoot", "RightFoot"].map(n => Math.min(...[TOE, SOLE].map(o => at(f, INDEX[n])[1] + qRotate(turn(f, INDEX[n]), o)[1] * s)));
			return { frame: f, joints: fromDoc.map(j => j.pos.map(r5)), quats: fromDoc.map(j => j.quat.map(r5)), lowestJointY: r5(Math.min(...Array.from({ length: 17 }, (_, j) => at(f, j)[1]))), lowestFootY: r5(Math.min(...feet)),
				parts: parts.map(p => { const d = qRotate(turn(f, p.joint), p.c.map(v => v * s)), a = at(f, p.joint); return { name: p.name, centre: [a[0] + d[0], a[1] + d[1], a[2] + d[2]].map(r5), quat: turn(f, p.joint).map(r5), half: p.h.map(v => r5(v * s)) }; }) };
		});
		if (worst > 2e-4) throw new Error(`${name}: ${c.id}: the joints read from the document are ${worst.toFixed(5)} m from the clip's`);
		return { id: studioId, writerId: c.id, scale: s, castScale: scaleOf(s, BODY), standingHeightM: standingHeight(cast, LOOK), documentAgainstClipM: r5(worst), frames };
	});
	// inside.mjs insideRows: a body (its drawn solids) inside a prop past LIMIT; contacts.js contactsOf: where bodies meet objects
	const inside = insideRows(clip, built.aux, { def: world, spec: asBuilt, look: LOOK, bodies: true }).map(e => ({ key: e.key, who: e.who ?? null, part: e.part, prop: e.prop, valueMm: r5(e.value), limitMm: r5(e.limit), frame: e.frame, frames: e.frames, first: e.first, last: e.last }));
	const contact = aux => [...contactsOf(clip, aux, LOOK)].map(([prop, list]) => ({ prop, studioId: installed.placed[prop] ?? null, line: contactLine(prop, list), rows: list.map(r => ({ who: r.who, part: r.part, from: r.from, to: r.to, at: r.at.map(r3), tied: Boolean(r.tied), ...(r.free ? { free: true } : {}) })) }));
	const tracks = Object.fromEntries(state.characters.filter(r => r.motionTake?.spec?.raw).map(r => [r.id, Object.keys(r.motionTake.spec.raw.objects ?? {})]));
	const facts = {
		look: LOOK, lookBody: BODY, fps: FPS, frames: F, sampleFrames: sample,
		ids: { characters: Object.fromEntries(clip.characters.map(c => [c.id, studioIdOf(c.id)])), props: installed.placed },
		installed: { characterIds: installed.characterIds, objectIds: installed.objectIds, moved: installed.moved ?? [], moving: installed.moving ?? [], bodies: installed.bodies ?? [], actions: done, objectTracks: tracks },
		agent: factsOf({ clip, spec, told: [], ids: Object.fromEntries(clip.characters.map(c => [c.id, studioIdOf(c.id)])) }), // bin/agent/motion-facts.mjs
		travel: travel(clip, built.aux, asBuilt).map(t => ({ who: t.who, a: t.a, b: t.b, verb: t.verb, distance: r5(t.distance), seconds: r5(t.seconds), speed: r5(t.speed), steps: t.steps, cadence: t.cadence === null ? null : r5(t.cadence), told: t.told })),
		rows: rows.map(row), insideLimitM: INSIDE_LIMIT, inside, contacts: { fromClipAlone: contact(null), withEngineFacts: contact(built.aux) },
		bodies, notes: clip.notes ?? [],
	};
	return { before, after: out, motion: { scene, spec, world, studioScene: studio.scene }, facts };
}

// ---- the cases ---------------------------------------------------------------------------------------------------
// An imported character as a project saves it: its own model id, the adapted rig and the adapter's report. The kernel
// carries every field and reads none (CONTRACT-HUMAN.md 2.4): the three fields below are stand-ins of the right kinds.

const CASES = [
	{ name: "h01-stand", frames: 96, cast: [{ id: "char-h1", x: 0.4, z: -0.3, rot: 30 }],
		scene: { frames: 96, characters: [{ id: "char_h1", at: [0.4, -0.3], heading: 30 }], props: [] },
		spec: { char_h1: [[0, "idle"], [24, "pose", { R: [-0.25, 0.35, 0.3], over: 18 }], [60, "pose", { R: "rest", over: 18 }]] } },
	// the post stands on the walked line: the engine walks through it, so the inside rows have a body in a set object
	{ name: "h02-walk", frames: 168, set: [{ name: "post", size: [0.2, 1.2, 0.2], at: [0, 0, 0.33] }], cast: [{ id: "char-h1", x: -1.5, z: 0, rot: 90 }],
		scene: { frames: 168, characters: [{ id: "char_h1", at: [-1.5, 0], heading: 90 }], props: [{ id: "post", size: [0.2, 1.2, 0.2], at: [0, 0.6, 0.33] }] },
		spec: { char_h1: [[0, "idle"], [12, "walk", { to: [1.2, 0.6] }], [120, "turn", { heading: 180 }], [150, "idle"]] } },
	{ name: "h03-sit", frames: 216, set: [{ name: "bench", size: [1.2, 0.45, 0.4], at: [0, 0, 1.6], color: "#8a6f4d" }, { name: "wall", size: [3, 2.2, 0.15], at: [0, 0, 2.4] }],
		cast: [{ id: "char-h1", x: 0, z: 0, rot: 0 }],
		scene: { frames: 216, characters: [{ id: "char_h1", at: [0, 0], heading: 0 }], props: [{ id: "bench", size: [1.2, 0.45, 0.4], at: [0, 0.225, 1.6] }] },
		spec: { char_h1: [[0, "walk", { to: [0, 1.15], heading: 180 }], [84, "sit", { on: "bench" }], [132, "idle"], [168, "stand"]] } },
	{ name: "h04-two", frames: 192, set: [{ name: "crate", size: [0.4, 0.4, 0.4], at: [1.0, 0, 0.9] }],
		cast: [{ id: "char-h1", x: 0, z: 0, rot: 90 }],
		// a cast row is told to the writer under its id made a word (scene.js idFor: char-h1 is char_h1); the second body and the block are not in the Studio yet: the install adds them (a cast row "lowvis-b", a stand-in)
		scene: { frames: 192, characters: [{ id: "char_h1", at: [0, 0], heading: 90 }, { id: "b", at: [2.4, 0], heading: 270, scale: 0.9, tint: "#8fa8c2" }],
			props: [{ id: "crate", size: [0.4, 0.4, 0.4], at: [1.0, 0.2, 0.9] }, { id: "block", size: [0.3, 0.2, 0.2], at: [1.0, 0.5, 0.9], moves: true }] },
		spec: { char_h1: [[0, "walk", { to: [1.0, 0.35], heading: 0 }], [72, "carry", { prop: "block", at: [0, 0.15, 0.3], over: 20 }], [110, "walk", { to: [1.6, 0], heading: 90 }], [0, "pose", { look: "b" }]],
			b: [[0, "idle"], [0, "pose", { look: "char_h1" }], [96, "walk", { to: [2.1, 0], steps: 2 }]] } },
	{ name: "h05-imported", frames: 120, cast: [{ id: "char-h1", x: 0, z: 0, rot: 0 }],
		scene: { frames: 120, characters: [{ id: "char_h1", at: [0, 0], heading: 0 }], props: [] },
		spec: { char_h1: [[0, "idle"], [20, "kneel", { over: 40 }], [80, "stand", { over: 30 }]] },
		after(state) {
			// a row as an imported character is saved (src/character-rig.js importedRigOf: its model id, adaptedRig, rigImport),
			// written here as text because the importer needs a mesh file: the kernel carries it and names it not measured
			state.imported = { id: "char-imp", model: "rig-0a1b2c3d", x: 1.5, y: 0, z: 0.5, rot: -90, scale: 1, hidden: false, parent: null, tint: null, pose: null, posture: "stand", identityImage: null, subject: "a tall robot",
				layer: { waypoints: [] }, ikEdits: null, motionTake: null,
				adaptedRig: { model: "rig-0a1b2c3d", units: "cm", bones: [{ name: "Hips", parent: -1, localPos: [0, 98, 0], localQuat: [0, 0, 0, 1], worldPos: [0, 98, 0], worldQuat: [0, 0, 0, 1] }], landmarks: {} },
				rigImport: { assetId: "asset-0a1b2c3d", template: null, report: { matched: 1, missing: [] } } };
		} },
];

mkdirSync(here, { recursive: true });
for (const one of CASES) {
	const made = await build(one);
	let text = made.after.text;
	if (one.name === "h05-imported") {
		// the imported row is added to the saved text itself: createCharacterEntry would drop a rig it cannot build (scenes.js:136,172)
		const doc = JSON.parse(text), state = {}; one.after(state);
		doc.scenes.scenes[0].stage.characters.push(state.imported);
		text = JSON.stringify(doc, null, 2);
		made.facts.carried = [{ what: "character", id: "char-imp", why: "an imported rig (model rig-0a1b2c3d): carried, not measured, not drawn" }];
	}
	writeFileSync(join(here, `${one.name}.before.cclayproject`), `${made.before.text}\n`);
	writeFileSync(join(here, `${one.name}.cclayproject`), `${text}\n`);
	writeFileSync(join(here, `${one.name}.motion.json`), `${JSON.stringify(made.motion, null, 2)}\n`);
	writeFileSync(join(here, `${one.name}.facts.json`), `${JSON.stringify(made.facts, null, 1)}\n`);
	const scene = JSON.parse(text).scenes.scenes[0];
	console.log(`${one.name}: ${scene.objects.length} objects, ${scene.stage.characters.length} characters (${scene.stage.characters.filter(c => c.motionTake).length} with a take), ${scene.shotDocument?.frameCount} frames, ${made.facts.rows.length} rows, ${made.facts.inside.length} inside, document against clip ${Math.max(...made.facts.bodies.map(b => b.documentAgainstClipM))} m`);
}

// ---- the tables cc-body embeds -------------------------------------------------------------------------------------
const data = {
	source: "native/kernel/crates/cc-motion/rigs/x-bot-tpose.json, src/lowvis/rig17.js, src/lowvis/looks/solids.js (engine-simple/body-parts.js; the solids as inside.mjs reads them), src/lowvis/studio/figure.js, src/lowvis/engine-simple/solve.js",
	rig: { model: xBot.model, units: "cm", bones: BONES.map(b => ({ name: b.name, parent: b.parent, localPos: b.localPos, localQuat: b.localQuat, worldQuat: b.worldQuat })) },
	joints: JOINTS.map((n, j) => ({ name: n, parent: PARENT[j], bone: BONES.findIndex(b => b.name === n), rest: REST[j] })),
	tips: TIPS, toe: TOE, sole: SOLE,
	// solids: each convex solid the look draws (src/lowvis/looks/solids.js, the hands left out), in its joint's frame at
	// the rig's size, as src/lowvis/pi/inside.mjs reads them: corners v, face normals n, edges e [i, j, normal, normal]
	looks: Object.fromEntries(["cube", "block"].map(look => [look, { body: lookBody(look), stands: standingHeight({ model: "x-bot-tpose", scale: 1 / lookBody(look) }, look), parts: bodyParts(look).map(p => ({ name: p.name, joint: p.joint, c: p.c, h: p.h })),
		solids: LOOK_SOLIDS[bodyLook(look)]().map(o => ({ joint: o.joint, c: o.c, h: o.h, v: o.v, n: o.n, e: o.e })) }])),
	defaultLook: "cube",
};
mkdirSync(join(here, "../crates/cc-body/data"), { recursive: true });
writeFileSync(join(here, "../crates/cc-body/data/body-data.json"), `${JSON.stringify(data)}\n`);
console.log(`body-data.json: ${data.rig.bones.length} bones, ${data.joints.length} joints, looks ${Object.keys(data.looks).join(", ")}`);
