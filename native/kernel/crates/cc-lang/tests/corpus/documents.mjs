// The documents the base's own Studio functions build for every one-run script of the corpus (corpus.json), made
// the way native/kernel/fixtures/generate.mjs makes the fixtures (that file's build(), repeated here because it
// runs its fixtures when imported). For each script it records the document or the base's error, and what the
// base measured while it built: every rest height it asked, and where each person stands at each shot's frames.
// tests/corpus_documents.rs answers the kernel's measurement from these records and compares the documents.
//   node native/kernel/crates/cc-lang/tests/corpus/documents.mjs      (from the repository root, node_modules installed)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as THREE from "three";

Date.now = () => 0;
const here = dirname(fileURLToPath(import.meta.url));
const root = "../../../../../../";
const { runScript, thingRecipe } = await import(`${root}bin/agent/box-script.mjs`);
const { createSculptObject, updateSceneObject } = await import(`${root}src/scene-objects.js`);
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await import(`${root}src/scenes.js`);
const { createProjectDocument } = await import(`${root}src/project.js`);
const { createShotAuthoringDocument } = await import(`${root}src/shot-authoring.js`);
const { addShotAtFrame, resizeShot } = await import(`${root}src/cuts.js`);
const { frameDraft } = await import(`${root}src/studio-agent-commands.js`);
const { pinRest, restHeight } = await import(`${root}src/box-person-path.js`);
const { setView } = await import(`${root}src/box-person-probe.js`);
const { buildSculptGroup } = await import(`${root}src/sculpt-geometry.js`);
const { proxyFigureBounds } = await import(`${root}src/character-kind.js`);
const { placementAt } = await import(`${root}src/root-path.js`);
const { judgeNextWaypoint } = await import(`${root}src/kernel/page-math.js`);
const { withFormLook } = await import(`${root}src/domains/cast-form-look.js`);
const { createStableItemId } = await import(`${root}src/stable-items.js`);
const { fovToFocalMm, shotAspectRatio } = await import(`${root}src/shot.js`);

const FPS = 24, FRAME_COUNT = 360, DEG = Math.PI / 180;
const round2 = v => Math.round(v * 100) / 100;
const clampRoot = v => Math.max(-11, Math.min(11, v));
const DEFAULT_LENS_FOV_DEG = 45;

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

function build(source, records) {
	const result = runScript(source);
	const of = kind => result.touched.filter(n => result.decls.get(n)?.value.kind === kind);
	const ids = new Map(), { rests, placements } = records;
	let objects = [];
	for (const n of of("thing")) {
		const t = result.decls.get(n).value;
		const placement = { x: round2(t.at.x), y: round2(t.at.y), z: round2(t.at.z), rot: round2(t.turn) };
		const made = createSculptObject({ recipe: thingRecipe(t), name: n }, objects, placement);
		if (made.error) throw new Error(`${n}: ${made.error}`);
		const row = updateSceneObject([made.object], made.object.id, { ...placement, name: n })[0];
		objects = [...objects, row];
		ids.set(n, row.id);
	}
	const stage3 = stageOf(objects), set = () => setView(stage3);
	const rest = (posture, x, z, heading = 0, scale = 1) => {
		const r = restHeight({ posture, x, z, heading, scale, set: set() });
		rests.push({ posture, x, z, heading, scale, y: r.y });
		return r;
	};
	globalThis.__cozyclayBoxPerson = { restHeight: rest };
	let characters = [];
	for (const n of of("person")) {
		const p = result.decls.get(n).value;
		const sent = { model: "proxy-figure", posture: p.posture, x: p.at.x, z: p.at.z, rot: p.face, ...(p.color ? { tint: p.color } : {}), ...(p.scale ? { scale: p.scale } : {}) };
		const row = createCharacterEntry({ ...sent, id: createStableItemId("character") }, characters.length);
		characters = withFormLook("box", characters, [...characters, row]).map((entry, i) => createCharacterEntry(entry, i));
		ids.set(n, row.id);
		for (const pin of p.pins) {
			const character = characters.find(c => c.id === row.id), ordered = [...character.layer.waypoints].sort((a, b) => a.frame - b.frame);
			const x = clampRoot(pin.x), z = clampRoot(pin.z), start = { frame: 0, x: character.x, z: character.z };
			if (ordered.length + 1 > 32) throw new Error(`${n}: The root path is capped at 32 waypoints`);
			if (pin.frame < 1 || pin.frame > FRAME_COUNT - 1) throw new Error(`${n}: frame ${pin.frame} is outside the root path's frames`);
			const insertAt = ordered.findIndex(w => w.frame > pin.frame), index = insertAt === -1 ? ordered.length : insertAt;
			const held = ["stand", "sit", "lie"].includes(pin.posture) ? pin.posture : undefined;
			const waypoint = { id: createStableItemId("waypoint"), frame: pin.frame, x, z, heading: Number.isFinite(pin.face) ? pin.face : null, ...(held ? { posture: held } : {}),
				y: pinRest(rest, { character, before: ordered.slice(0, index), start, x, z, posture: held, height: pin.y ?? null, facing: pin.face ?? null }) };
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
	let shots = [];
	const people = [...result.decls].filter(([, d]) => d.value.kind === "person").map(([n]) => n);
	const shotNames = of("shot").sort((a, b) => result.decls.get(a).value.start - result.decls.get(b).value.start);
	for (const n of shotNames) {
		const s = result.decls.get(n).value;
		const subjectIds = (s.subjects ?? people).filter(x => result.decls.get(x)?.value.kind === "person").map(x => ids.get(x));
		if (!subjectIds.length) throw new Error(`${n}: a shot needs at least one person in the scene to frame`);
		for (const c of characters) placements.push({ start: [c.x, c.z], frame: s.start, at: placementAt(c, s.start) });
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
	const project = createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: scene.id, scenes: [scene] }, workspaceLayout: null, name: "corpus", form: "box", savedAt: 1757000000000 });
	return { project };
}

const corpus = JSON.parse(readFileSync(join(here, "corpus.json"), "utf8"));
const out = [];
for (const c of corpus) {
	if (c.before !== null || !c.js.ok) continue;
	// what the base measured is kept also when it refuses: the kernel asks the same before it refuses
	const records = { rests: [], placements: [] };
	try {
		const { project } = build(c.script, records);
		out.push({ name: c.name, script: c.script, ok: true, document: JSON.parse(JSON.stringify(project)), ...records });
	} catch (error) {
		out.push({ name: c.name, script: c.script, ok: false, error: String(error?.message ?? error), ...records });
	}
}
const ascii = text => text.replace(/[\u007f-\uffff]/g, c => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`);
writeFileSync(join(here, "documents.json"), `${ascii(JSON.stringify(out))}\n`);
console.log(`${out.length} one-run scripts: ${out.filter(x => x.ok).length} documents built by the base, ${out.filter(x => !x.ok).length} refused by it`);
