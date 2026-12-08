// Makes the kernel's shared fixtures from the base's own JavaScript, in Node (no browser):
//   node native/kernel/fixtures/generate.mjs            (from the repository root, with node_modules installed)
// For every scripts/<name>.script it writes
//   <name>.decls.json     what the scene language declares (bin/agent/box-script.mjs runScript)
//   <name>.cclayproject   the project document the Studio's own functions build from the script's declarations
//   <name>.facts.json     what today's JavaScript measures on that document
// How each record is made, and which Studio code makes it, is in README.md beside this file. Ids and savedAt come
// from a fixed clock, so a second run writes the same bytes.
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as THREE from "three";

Date.now = () => 0; // stable-items.js and scenes.js stamp ids with the clock
const { runScript, thingRecipe } = await import("../../../bin/agent/box-script.mjs");
const { createSculptObject, updateSceneObject } = await import("../../../src/scene-objects.js");
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await import("../../../src/scenes.js");
const { createProjectDocument, readProjectDocument } = await import("../../../src/project.js");
const { createShotAuthoringDocument } = await import("../../../src/shot-authoring.js");
const { addShotAtFrame, resizeShot, shotAtFrame } = await import("../../../src/cuts.js");
const { frameDraft, sampledFramingChecks } = await import("../../../src/studio-agent-commands.js");
const { boxPersonFacts, pinRest, restHeight } = await import("../../../src/box-person-path.js");
const { setView } = await import("../../../src/box-person-probe.js");
const { buildSculptGroup } = await import("../../../src/sculpt-geometry.js");
const { sculptBuildReport } = await import("../../../src/sculpt-report.js");
const { proxyFigureBounds } = await import("../../../src/character-kind.js");
const { placementAt } = await import("../../../src/root-path.js");
const { judgeNextWaypoint } = await import("../../../src/motion/waypoints.js");
const { sampleAt } = await import("../../../src/sample-at.js");
const { shotSubjectTrack } = await import("../../../src/camera-direction.js");
const { withFormLook } = await import("../../../src/domains/cast-form-look.js");
const { createStableItemId } = await import("../../../src/stable-items.js");
const { fovToFocalMm, shotAspectRatio } = await import("../../../src/shot.js");
const { sampleContactSheetFrames } = await import("../../../src/studio-contact-sheet.js");

const here = dirname(fileURLToPath(import.meta.url));
const FPS = 24, FRAME_COUNT = 360, DEG = Math.PI / 180;
const round2 = v => Math.round(v * 100) / 100;
const clampRoot = v => Math.max(-11, Math.min(11, v)); // src/domains/cast.js clampRootPosition
const DEFAULT_LENS_FOV_DEG = 45; // src/stage-startup-defaults.js PRESETS.medium.fov: the lens of a new project's shot camera

/** The drawn set as the Studio page holds it (src/props.jsx: one group per object record, the sculpt's meshes inside). */
function stageOf(objects) {
	const scene = new THREE.Scene(), material = new THREE.MeshBasicMaterial();
	for (const o of objects) {
		const group = new THREE.Group();
		group.userData.sceneObjectId = o.id;
		group.position.set(o.x, o.y ?? 0, o.z);
		group.rotation.set((o.rotX ?? 0) * DEG, o.rot * DEG, (o.rotZ ?? 0) * DEG);
		group.scale.set(o.scaleX ?? 1, o.scaleY ?? 1, o.scaleZ ?? 1);
		group.visible = !o.hidden;
		group.add(buildSculptGroup(o.recipe, { materialFor: () => material }));
		scene.add(group);
	}
	scene.updateMatrixWorld(true);
	return scene;
}

/** One script through the Studio's own record makers, in the order bin/agent/box-script-tools.mjs applies it. */
function build(source, { form = "box", name, extraCharacters = [] } = {}) {
	const result = runScript(source);
	const of = kind => result.touched.filter(n => result.decls.get(n).value.kind === kind);
	const ids = new Map(), notes = [];

	// things: object.sculpt (src/commands/object-sculpt.js, the branch without id)
	let objects = [];
	for (const n of of("thing")) {
		const t = result.decls.get(n).value;
		const placement = { x: round2(t.at.x), y: round2(t.at.y), z: round2(t.at.z), rot: round2(t.turn) };
		const made = createSculptObject({ recipe: thingRecipe(t), name: n }, objects, placement);
		if (made.error) throw new Error(`${n}: ${made.error}`);
		const row = updateSceneObject([made.object], made.object.id, { ...placement, name: n })[0];
		objects = [...objects, row];
		ids.set(n, row.id);
		notes.push({ name: n, boxCheck: /Box check: (.*?)\. Spans/.exec(sculptBuildReport(row.recipe, 200))?.[1] ?? null });
	}
	const stage3 = stageOf(objects), set = () => setView(stage3);
	globalThis.__cozyclayBoxPerson = { restHeight: (posture, x, z, heading = 0, scale = 1) => restHeight({ posture, x, z, heading, scale, set: set() }) };

	// people: character.add (src/commands/cast.js) through the cast write (src/domains/cast.js writeState: withFormLook
	// rests a new sitting or lying figure), then each pin as addCharacterWaypoint writes it
	let characters = extraCharacters.map((row, i) => createCharacterEntry(row, i));
	for (const n of of("person")) {
		const p = result.decls.get(n).value;
		const sent = { model: "proxy-figure", posture: p.posture, x: p.at.x, z: p.at.z, rot: p.face, ...(p.color ? { tint: p.color } : {}), ...(p.scale ? { scale: p.scale } : {}) };
		const row = createCharacterEntry({ ...sent, id: createStableItemId("character") }, characters.length);
		characters = withFormLook(form, characters, [...characters, row]).map((entry, i) => createCharacterEntry(entry, i));
		ids.set(n, row.id);
		for (const pin of p.pins) {
			const character = characters.find(c => c.id === row.id), ordered = [...character.layer.waypoints].sort((a, b) => a.frame - b.frame);
			const x = clampRoot(pin.x), z = clampRoot(pin.z), start = { frame: 0, x: character.x, z: character.z };
			if (pin.frame < 1 || pin.frame > FRAME_COUNT - 1) throw new Error(`${n}: frame ${pin.frame} is outside the root path's frames`);
			const insertAt = ordered.findIndex(w => w.frame > pin.frame), index = insertAt === -1 ? ordered.length : insertAt;
			const held = ["stand", "sit", "lie"].includes(pin.posture) ? pin.posture : undefined;
			const waypoint = { id: createStableItemId("waypoint"), frame: pin.frame, x, z, heading: Number.isFinite(pin.face) ? pin.face : null, ...(held ? { posture: held } : {}),
				y: pinRest(globalThis.__cozyclayBoxPerson.restHeight, { character, before: ordered.slice(0, index), start, x, z, posture: held, height: pin.y ?? null, facing: pin.face ?? null }) };
			const next = [...ordered.slice(0, index), waypoint, ...ordered.slice(index)];
			const previous = index > 0 ? next[index - 1] : start, beforePrevious = index > 1 ? next[index - 2] : null;
			const verdict = judgeNextWaypoint(previous, waypoint, FPS, beforePrevious, { slowLegs: true });
			if (!verdict.ok) throw new Error(`${n}: pin ${pin.frame} not placed: ${verdict.error}`);
			characters = characters.map(c => (c.id === row.id ? createCharacterEntry({ ...c, layer: { ...c.layer, waypoints: next } }) : c));
		}
	}
	const stage = createSceneStage({ characters });
	const filmback = { sensorId: stage.sensorId, aspectRatio: shotAspectRatio(stage.shotAspect) };
	const liveCamera = { position: { x: 0, y: 1.5, z: 5 }, lookAt: { x: 0, y: 1.3, z: 0 }, focalMm: fovToFocalMm(DEFAULT_LENS_FOV_DEG * DEG, filmback.sensorId, filmback.aspectRatio) };
	const ports = { bounds: ({ entity, frame }) => proxyFigureBounds(entity, placementAt(characters.find(c => c.id === entity.id) ?? entity, frame)) };

	// shots, in start order: operate_studio { frame }, shot.create, shot.setRange, frame_shot (src/commands/shot.js,
	// src/studio-agent-commands.js frameDraft), then one frame_shot per key
	let shots = [];
	const people = of("person"), shotNames = of("shot").sort((a, b) => result.decls.get(a).value.start - result.decls.get(b).value.start);
	for (const n of shotNames) {
		const s = result.decls.get(n).value;
		const subjectIds = (s.subjects ?? people).filter(x => result.decls.get(x)?.value.kind === "person").map(x => ids.get(x));
		const before = shots;
		shots = addShotAtFrame(shots, s.start, FRAME_COUNT, { pos: { x: 0, y: 1.5, z: 5 }, yaw: 0, pitch: 0, fovDeg: DEFAULT_LENS_FOV_DEG });
		const id = shots.find(row => !before.includes(row))?.id;
		if (!id) throw new Error(`${n}: no free frames for a shot at ${s.start}`);
		const shot = shots.find(row => row.id === id), startFrame = s.start, endFrame = Math.min(s.end, FRAME_COUNT) - 1;
		for (const [edge, frame] of startFrame > shot.endFrame ? [["end", endFrame], ["start", startFrame]] : [["start", startFrame], ["end", endFrame]]) shots = resizeShot(shots, id, edge, frame, FRAME_COUNT);
		const frame = (framing, keyAtFrame) => {
			const state = { characters, objects, frameCount: FRAME_COUNT, frame: keyAtFrame, camera: liveCamera, filmback, shotDocument: { shots }, selectedShotId: id };
			const plan = frameDraft({ name: "frame_shot", args: { shotId: id, subjectIds, framing, keyAtFrame } }, state, ports);
			shots = plan.draft.shotDocument.shots;
		};
		frame(s.exact ? { exact: s.exact } : { intent: { level: "eye", view: "front", ...s.intent } }, s.start);
		for (const k of s.keys ?? []) frame({ exact: { position: k.position, lookAt: k.lookAt, focalMm: k.focalMm } }, k.frame);
		ids.set(n, id);
	}
	const shotDocument = shots.length ? createShotAuthoringDocument({ shots, frameCount: FRAME_COUNT }) : null;
	const scene = { ...createScene("SCENE 01"), id: "scene-k1", objects, shotDocument, stage };
	const project = createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: scene.id, scenes: [scene] }, workspaceLayout: null, name, form, savedAt: 1757000000000 });

	// what today's JavaScript measures: every box person's path against the drawn set (src/box-person-path.js through
	// the page's probe, src/box-person-probe.js), and each shot's framing over the frames verify_result samples
	// (src/studio-agent-commands.js sampledFramingChecks), with the camera of the frame sampled as App.jsx
	// sampleStudioStateAt samples it (src/sample-at.js, anchored on the shot's subjects: src/camera-direction.js)
	const nameOf = new Map([...ids].map(([n, id]) => [id, n]));
	const facts = boxPersonFacts({ characters, objects, frameCount: FRAME_COUNT, set: setView(stage3, objects) });
	const savedShots = shotDocument?.shots ?? [];
	const anchorTrack = shotSubjectTrack({ characters, objects, shots: savedShots, frameCount: FRAME_COUNT, fps: FPS, activeId: characters[0]?.id ?? null, clipOf: () => null });
	const playback = { frameCount: FRAME_COUNT, filmback, sensorId: filmback.sensorId, cameraAnchorTrack: anchorTrack };
	const cameraAt = frame => {
		const sampled = sampleAt(playback, shotAtFrame(savedShots, frame), frame).camera;
		if (!sampled) return null;
		const cp = Math.cos(sampled.pitch), position = { ...sampled.pos };
		return { position, lookAt: { x: position.x - Math.sin(sampled.yaw) * cp, y: position.y + Math.sin(sampled.pitch), z: position.z - Math.cos(sampled.yaw) * cp },
			focalMm: fovToFocalMm(sampled.fovDeg * DEG, filmback.sensorId, filmback.aspectRatio), sensorId: filmback.sensorId, yaw: sampled.yaw, pitch: sampled.pitch, fovDeg: sampled.fovDeg };
	};
	const shotFacts = savedShots.map(shot => {
		const frames = sampleContactSheetFrames({ startFrame: shot.startFrame, endFrameExclusive: shot.endFrame + 1 }, FRAME_COUNT);
		const base = { characters, objects, frameCount: FRAME_COUNT, filmback, shotDocument: { shots: savedShots }, camera: cameraAt(shot.startFrame), frame: shot.startFrame };
		const sampling = { ...ports, sampleStateAt: (frame, state) => ({ ...state, frame, camera: cameraAt(frame) ?? state.camera }) };
		const subjectIds = shot.subjectIds ?? [];
		let framing;
		try { framing = subjectIds.length ? sampledFramingChecks(subjectIds, base, sampling, frames) : null; } catch (error) { framing = { notMeasured: `${error.code ?? ""} ${error.message}`.trim() }; }
		const cameras = [shot.startFrame, Math.round((shot.startFrame + shot.endFrame) / 2), shot.endFrame].map(frame => { const c = cameraAt(frame); return { frame, position: c.position, yaw: c.yaw, pitch: c.pitch, fovDeg: c.fovDeg }; });
		return { shotId: shot.id, name: nameOf.get(shot.id) ?? null, range: [shot.startFrame, shot.endFrame], subjectIds, cameras,
			framing: framing && !framing.notMeasured ? { derivedSize: framing.derivedSize, sampledFrames: framing.sampledFrames, sampledChecks: framing.sampledChecks, issueFrames: framing.issueFrames } : framing };
	});
	const placements = characters.filter(c => c.model === "proxy-figure").map(c => ({ id: c.id, frames: [0, 1, 12, 24, 30, 31, 48, 60, 96, 110, 116, 120, 200, 359].map(frame => { const at = placementAt(c, frame); return { frame, x: at.x, y: at.y ?? 0, z: at.z, rot: at.rot, posture: at.posture }; }) }));
	// what the language itself declares (bin/agent/box-script.mjs runScript), before any record is made: the ground
	// truth the Rust language is compared with
	const decls = { names: [...result.decls].map(([n, d]) => ({ name: n, line: d.line, source: d.source, value: d.value })), vars: [...result.vars].map(([n, v]) => ({ name: n, value: v })),
		macros: [...result.macros.keys()], touched: result.touched, deletes: result.deletes, queries: result.queries };
	return { project, decls, facts: { names: Object.fromEntries(ids), boxChecks: notes, people: Object.fromEntries([...facts].map(([id, rows]) => [id, rows])), placements, shots: shotFacts } };
}

// A rig character as a project saves it (src/scenes.js createCharacterEntry), with a pose, IK edits and a take the
// kernel carries and does not interpret, and fields no kernel type names (they must come back unchanged).
const RIG_CHARACTER = { id: "char-rig", model: "x-bot-tpose", x: -1.5, z: 2, rot: 135, look: null, subject: "a courier in a yellow raincoat",
	pose: { id: "edited:char-rig", label: "Edited pose", prompt: "in the exact body pose shown in the blocking frame", bones: { mixamorigSpine: [0.05, 0, 0, 0.9987], mixamorigLeftArm: [0.3, 0.1, -0.2, 0.927] }, rootY: -0.02 },
	layer: { waypoints: [{ id: "waypoint-rig-1", frame: 48, x: -0.5, z: 3, heading: null }] },
	// IK edits in the shapes the Studio writes them: a key row as encodeMotionKeys writes it, a range pin as
	// normalizeRangePin returns it (src/motion/range-pin.js) and its residuals as [pin id, [{ frame, errorM }]]
	ikEdits: { keys: [{ frame: 12, tracks: { leftHand: { p: { x: 0.4, y: 1.1, z: 0.3 }, pin: "pin-1" } } }],
		pins: [{ id: "pin-1", track: "leftHand", startFrame: 12, endFrame: 40, blend: 6, target: { space: "world", position: [0.4, 1.1, 0.3] } }],
		pinResiduals: [["pin-1", [{ frame: 12, errorM: 0.004 }]]] } };

const OPTIONS = { "06-human-carried": { extraCharacters: [RIG_CHARACTER] }, "07-empty": { form: "box" } };
const names = readdirSync(join(here, "scripts")).filter(f => f.endsWith(".script")).map(f => f.slice(0, -7)).sort();
for (const name of names) {
	const source = readFileSync(join(here, "scripts", `${name}.script`), "utf8");
	const { project, facts, decls } = build(source, { name, ...(OPTIONS[name] ?? {}) });
	writeFileSync(join(here, `${name}.decls.json`), `${JSON.stringify(decls, null, 2)}\n`);
	if (name === "06-human-carried") {
		// what a later Studio version or another tool may have written: the kernel keeps what it does not know
		project.futureField = { note: "a top-level field no reader of today knows", list: [1, 2.5, -3e-7, 1e21] };
		project.scenes.scenes[0].stage.unknownStageField = { a: null, b: [true, false] };
		project.scenes.scenes[0].objects[0].unknownObjectField = "kept";
	}
	const text = JSON.stringify(project, null, 2);
	const read = readProjectDocument(text);
	if (!read.ok) throw new Error(`${name}: the Studio's reader refuses it: ${read.reason}`);
	writeFileSync(join(here, `${name}.cclayproject`), `${text}\n`);
	writeFileSync(join(here, `${name}.facts.json`), `${JSON.stringify(facts, null, 2)}\n`);
	console.log(`${name}: ${project.scenes.scenes[0].objects.length} objects, ${project.scenes.scenes[0].stage.characters.length} characters, ${project.scenes.scenes[0].shotDocument?.shots.length ?? 0} shots, ${Object.values(facts.people).flat().length} person facts`);
}
