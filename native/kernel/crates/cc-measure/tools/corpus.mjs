// The measure lane's ground truth beyond the fixtures: random box-project documents, measured by the base's own
// JavaScript in Node (no browser), for the kernel to be compared with (compare.mjs).
//   node native/kernel/crates/cc-measure/tools/corpus.mjs <out dir> [count=600] [seed=24] [roundness=0.1]
// (roundness 0 draws the page's parts with sharp edges: it isolates what the rounded edges change)
// Per document it writes doc-NNNN.cclayproject (made by the Studio's own record makers) and doc-NNNN.js.json:
// - people.page: src/box-person-path.js boxPersonFacts against the set view of src/box-person-probe.js setView over a
//   three.js scene built as the page builds it (src/props.jsx: one group per record, src/sculpt-geometry.js
//   buildSculptGroup inside: rounded edges, 32-bit vertices). three's scene graph, matrices and Raycaster run in Node;
//   only a renderer does not, and none is needed.
// - people.records: the same boxPersonFacts against a set view built here from the records' numbers (flat boxes,
//   64-bit), so a difference there is the measurement's logic, not the drawing.
// - rest.page / rest.records: restHeight at random spots, both ways.
// - placements: src/root-path.js placementAt at many frames.
// - boxChecks: src/sculpt-report.js sculptBuildReport per object.
// - cameras: src/sample-at.js sampleAt anchored by src/camera-direction.js shotSubjectTrack, at several frames.
// - framing: src/studio-agent-commands.js sampledFramingChecks over src/studio-contact-sheet.js frames.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import * as THREE from "three";

Date.now = () => 0;
const root = new URL("../../../../../", import.meta.url);
const imp = path => import(new URL(path, root).href);
const { createSculptObject } = await imp("src/scene-objects.js");
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await imp("src/scenes.js");
const { createProjectDocument, readProjectDocument } = await imp("src/project.js");
const { createShotAuthoringDocument } = await imp("src/shot-authoring.js");
const { createShot, shotAtFrame } = await imp("src/cuts.js");
const { sampledFramingChecks } = await imp("src/studio-agent-commands.js");
const { boxPersonFacts, pinRest, restHeight } = await imp("src/box-person-path.js");
const { setView } = await imp("src/box-person-probe.js");
const { buildSculptGroup } = await imp("src/sculpt-geometry.js");
const { sculptBuildReport } = await imp("src/sculpt-report.js");
const { proxyFigureBounds } = await imp("src/character-kind.js");
const { placementAt } = await imp("src/root-path.js");
const { sampleAt } = await imp("src/sample-at.js");
const { shotSubjectTrack } = await imp("src/camera-direction.js");
const { fovToFocalMm, shotAspectRatio } = await imp("src/shot.js");
const { sampleContactSheetFrames } = await imp("src/studio-contact-sheet.js");

const [outDir = "corpus", countArg = "600", seedArg = "24", roundnessArg = "0.1"] = process.argv.slice(2);
const ROUNDNESS = Number(roundnessArg);
const COUNT = Number(countArg), DEG = Math.PI / 180, FPS = 24;
mkdirSync(outDir, { recursive: true });

// a small seeded generator (mulberry32), so the corpus is the same every run
let state = Number(seedArg) >>> 0;
const rand = () => { state = (state + 0x6d2b79f5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const between = (a, b) => a + (b - a) * rand();
const int = (a, b) => Math.floor(between(a, b + 1));
const pick = list => list[int(0, list.length - 1)];
const chance = p => rand() < p;
const hex = () => `#${[0, 0, 0].map(() => int(0, 255).toString(16).padStart(2, "0")).join("")}`;

/** The page's drawn set (as fixtures/generate.mjs builds it). */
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

// ---- a set view from the records' numbers: flat boxes, 64-bit (the same questions setView answers) ----
const euler = (x, y, z) => { // three.js Euler XYZ as rows
	const a = Math.cos(x * DEG), b = Math.sin(x * DEG), c = Math.cos(y * DEG), d = Math.sin(y * DEG), e = Math.cos(z * DEG), f = Math.sin(z * DEG);
	const ae = a * e, af = a * f, be = b * e, bf = b * f;
	return [[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]];
};
const mm = (A, B) => A.map(row => [0, 1, 2].map(c => row[0] * B[0][c] + row[1] * B[1][c] + row[2] * B[2][c]));
const mv = (A, v) => A.map(row => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
function inv(m) {
	const d = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
	if (!(Math.abs(d) > 1e-15)) return null;
	const i = 1 / d;
	return [[(m[1][1] * m[2][2] - m[1][2] * m[2][1]) * i, (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * i, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * i],
		[(m[1][2] * m[2][0] - m[1][0] * m[2][2]) * i, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * i, (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * i],
		[(m[1][0] * m[2][1] - m[1][1] * m[2][0]) * i, (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * i, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * i]];
}
function recordSet(objects) {
	const boxes = [], mats = new Map();
	for (const o of objects) {
		if (o.hidden || o.renderer !== "sculpt") continue;
		const M = mm(euler(o.rotX ?? 0, o.rot ?? 0, o.rotZ ?? 0), [[o.scaleX ?? 1, 0, 0], [0, o.scaleY ?? 1, 0], [0, 0, o.scaleZ ?? 1]]);
		mats.set(o.id, M);
		for (const p of o.recipe.parts) {
			const axes = mm(mm(M, euler(...p.rotation)), [[p.size[0] / 2, 0, 0], [0, p.size[1] / 2, 0], [0, 0, p.size[2] / 2]]);
			const inverse = inv(axes);
			if (!inverse) continue;
			const c = mv(M, p.position);
			boxes.push({ id: o.id, center: [o.x + c[0], (o.y ?? 0) + c[1], o.z + c[2]], inverse });
		}
	}
	const line = (b, origin, dir) => {
		const o = mv(b.inverse, [origin[0] - b.center[0], origin[1] - b.center[1], origin[2] - b.center[2]]), d = mv(b.inverse, dir);
		let lo = -Infinity, hi = Infinity;
		for (let k = 0; k < 3; k++) {
			if (Math.abs(d[k]) < 1e-12) { if (Math.abs(o[k]) > 1) return null; continue; }
			const t0 = (-1 - o[k]) / d[k], t1 = (1 - o[k]) / d[k];
			lo = Math.max(lo, Math.min(t0, t1)); hi = Math.min(hi, Math.max(t0, t1));
			if (lo > hi) return null;
		}
		return [lo, hi];
	};
	return {
		// ends told to the nanometre, as the kernel's Set::column tells them
		column: (x, z) => boxes.flatMap(b => { const t = line(b, [x, 0, z], [0, 1, 0]), nm = v => Math.round(v * 1e9) / 1e9; return t ? [{ id: b.id, bottom: nm(t[0]), top: nm(t[1]) }] : []; }),
		along: (origin, direction, far) => {
			const n = Math.hypot(direction.x, direction.z), dir = [direction.x / n, 0, direction.z / n], hits = [];
			for (const b of boxes) { const t = line(b, [origin.x, origin.y, origin.z], dir); if (t && t[0] > 0 && t[0] <= far) hits.push({ id: b.id, distance: t[0] }); }
			return hits.sort((a, b) => a.distance - b.distance);
		},
		front: id => { const M = mats.get(id); if (!M) return null; return Math.hypot(M[0][2], M[2][2]) < 1e-6 ? null : Math.atan2(M[0][2], M[2][2]) / DEG; },
	};
}

// ---- random documents ----
function randomRecipe(rounded) {
	const parts = [], n = int(1, 4);
	let top = 0;
	for (let i = 0; i < n; i++) {
		const w = between(0.2, 2), h = between(0.08, 1.2), d = between(0.2, 2);
		const stack = i > 0 && chance(0.4);
		const y = (stack ? top : chance(0.15) ? between(0, 0.6) : 0) + h / 2;
		const position = [chance(0.5) ? 0 : between(-0.6, 0.6), y, chance(0.5) ? 0 : between(-0.6, 0.6)].map(rounded);
		const rotation = [0, chance(0.3) ? rounded(between(-90, 90)) : 0, 0];
		parts.push({ id: `b${i + 1}`, shape: "box", size: [w, h, d].map(v => Math.max(0.01, rounded(v))), position, rotation, color: chance(0.7) ? hex() : null, roundness: ROUNDNESS });
		top = Math.max(top, y + h / 2);
	}
	return { version: 1, parts: parts.map(p => (p.color ? p : (({ color, ...rest }) => rest)(p))) };
}

function randomDocument(index) {
	const rounded = chance(0.2) ? v => Math.round(v * 100) / 100 : v => v; // a fifth of the documents on a 1 cm grid, like scripts
	const frameCount = pick([240, 360, 480]);
	let objects = [];
	const objectCount = int(1, 12);
	for (let i = 0; i < objectCount; i++) {
		const made = createSculptObject({ recipe: randomRecipe(rounded), name: chance(0.85) ? `thing${i}` : "" }, objects, { x: rounded(between(-4, 4)), y: chance(0.1) ? rounded(between(0.1, 1)) : 0, z: rounded(between(-4, 4)), rot: rounded(between(-180, 180)) });
		if (made.error) continue;
		const o = made.object;
		if (chance(0.15)) { o.rotX = rounded(between(-20, 20)); o.rotZ = rounded(between(-20, 20)); }
		if (chance(0.15)) { o.scaleX = rounded(between(0.5, 1.5)); o.scaleY = rounded(between(0.5, 1.5)); o.scaleZ = rounded(between(0.5, 1.5)); }
		if (chance(0.05)) o.hidden = true;
		objects = [...objects, o];
	}
	const flat = recordSet(objects);
	const rest = (posture, x, z, heading = 0, scale = 1) => restHeight({ posture, x, z, heading, scale, set: flat });
	const characters = [];
	const people = int(1, 4);
	for (let i = 0; i < people; i++) {
		const posture = pick(["stand", "stand", "sit", "lie"]), x = rounded(between(-4, 4)), z = rounded(between(-4, 4)), rot = rounded(between(-180, 180)), scale = chance(0.5) ? 1 : rounded(between(0.6, 1.4));
		const y = posture === "stand" ? 0 : rest(posture, x, z, rot, scale).y;
		const pins = [], count = int(0, 5);
		let frame = 0, at = { x, z };
		for (let k = 0; k < count; k++) {
			const gap = int(8, 60);
			if (frame + gap > frameCount - 1) break;
			frame += gap;
			const reach = Math.min(2, (gap / FPS) * 3 * 0.9), angle = between(0, 2 * Math.PI), step = chance(0.15) ? 0 : between(0, reach);
			const px = rounded(Math.max(-11, Math.min(11, at.x + Math.sin(angle) * step))), pz = rounded(Math.max(-11, Math.min(11, at.z + Math.cos(angle) * step)));
			const pin = { id: `waypoint-${index}-${i}-${k}`, frame, x: px, z: pz, heading: chance(0.5) ? null : rounded(between(-180, 180)), ...(chance(0.4) ? { posture: pick(["stand", "sit", "lie"]) } : {}) };
			const character = { posture, rot, scale };
			pin.y = chance(0.3) ? rounded(between(0, 0.9)) : pinRest(rest, { character, before: pins, start: { frame: 0, x, z }, x: px, z: pz, posture: pin.posture, height: null, facing: pin.heading });
			pins.push(pin);
			at = { x: px, z: pz };
		}
		const row = createCharacterEntry({ id: `character-${index}-${i}`, model: "proxy-figure", posture, x, z, rot, y, scale, ...(chance(0.6) ? { tint: hex() } : {}), layer: { waypoints: pins } }, i);
		if (chance(0.05)) row.hidden = true;
		characters.push(row);
	}
	// shots: the timeline cut into one to three pieces
	const shots = [], shotCount = int(0, 3), cut = [0, ...Array.from({ length: shotCount }, () => int(10, frameCount - 10)).sort((a, b) => a - b), frameCount].filter((v, i, all) => i === 0 || v - all[i - 1] >= 6);
	for (let s = 0; s + 1 < cut.length && s < shotCount; s++) {
		const start = cut[s], end = cut[s + 1] - 1, keys = [], keyCount = int(1, 3);
		const target = pick(characters);
		for (let k = 0; k < keyCount; k++) {
			const frame = k === 0 ? start : int(start, end);
			if (keys.some(key => key.frame === frame)) continue;
			const distance = between(2, 10), angle = between(-Math.PI, Math.PI);
			const pos = { x: target.x + Math.sin(angle) * distance, y: between(0.3, 4), z: target.z + Math.cos(angle) * distance };
			const look = { x: target.x + between(-1, 1), y: between(0.2, 1.6), z: target.z + between(-1, 1) };
			const dx = look.x - pos.x, dy = look.y - pos.y, dz = look.z - pos.z;
			const framing = { pos, yaw: Math.atan2(-dx, -dz), pitch: Math.atan2(dy, Math.hypot(dx, dz)), fovDeg: between(20, 70), ...(chance(0.15) ? { rollDeg: between(-20, 20) } : {}) };
			keys.push({ id: `camera-key-${index}-${s}-${k}`, frame, ...(chance(0.6) ? { ease: pick(["easeInOut", "linear", "easeIn", "easeOut"]) } : {}), framing });
		}
		keys.sort((a, b) => a.frame - b.frame);
		const shot = createShot(`Shot ${s + 1}`, start, end, keys);
		const subjects = characters.filter(() => chance(0.6)).map(c => c.id);
		shots.push({ ...shot, id: `shot-${index}-${s}`, ...(subjects.length && !chance(0.15) ? { subjectIds: subjects } : {}), camera: { ...shot.camera, mode: "keys" } });
	}
	const stage = createSceneStage({ characters, shotAspect: pick(["16:9", "16:9", "2.39:1", "4:3", "1:1", "9:16"]), sensorId: pick(["fullFrame", "fullFrame", "super35", "super16", "65mm"]) });
	const shotDocument = shots.length || chance(0.5) ? createShotAuthoringDocument({ shots, frameCount }) : null;
	const scene = { ...createScene("SCENE 01"), id: "scene-k1", objects, shotDocument, stage };
	return createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: scene.id, scenes: [scene] }, workspaceLayout: null, name: `corpus ${index}`, form: "box", savedAt: 1757000000000 });
}

function measure(project) {
	const scene = project.scenes.scenes[0], objects = scene.objects, characters = scene.stage.characters;
	const frameCount = scene.shotDocument?.frameCount ?? 360;
	const page = setView(stageOf(objects), objects), flat = recordSet(objects);
	const toObject = facts => Object.fromEntries([...facts]);
	const people = { page: toObject(boxPersonFacts({ characters, objects, frameCount, set: page })), records: toObject(boxPersonFacts({ characters, objects, frameCount, set: flat })) };
	// rest heights at random spots, near the objects
	const restQueries = Array.from({ length: 12 }, () => { const o = objects.length ? pick(objects) : { x: 0, z: 0 }; return { posture: pick(["sit", "lie"]), x: o.x + between(-1, 1), z: o.z + between(-1, 1), heading: between(-180, 180), scale: chance(0.5) ? 1 : between(0.6, 1.4) }; });
	const rest = { page: restQueries.map(q => restHeight({ ...q, set: page })), records: restQueries.map(q => restHeight({ ...q, set: flat })) };
	const placements = Object.fromEntries(characters.map(c => {
		const last = Math.max(0, ...(c.layer?.waypoints ?? []).map(p => p.frame)) + 12;
		const frames = [...new Set([...Array.from({ length: Math.ceil(last / 3) + 1 }, (_, i) => i * 3), ...(c.layer?.waypoints ?? []).flatMap(p => [p.frame - 6, p.frame - 1, p.frame, p.frame + 0.5])])].filter(f => f >= 0).sort((a, b) => a - b);
		return [c.id, frames.map(frame => { const at = placementAt(c, frame); return { frame, x: at.x, y: at.y ?? 0, z: at.z, rot: at.rot, posture: at.posture }; })];
	}));
	const boxChecks = Object.fromEntries(objects.map(o => [o.id, /Box check: (.*?)\. Spans/.exec(sculptBuildReport(o.recipe, 1000))?.[1] ?? null]));
	// cameras and framing, sampled as App.jsx sampleStudioStateAt samples them (fixtures/generate.mjs)
	const shots = scene.shotDocument?.shots ?? [];
	const filmback = { sensorId: scene.stage.sensorId, aspectRatio: shotAspectRatio(scene.stage.shotAspect) };
	const anchorTrack = shotSubjectTrack({ characters, objects, shots, frameCount, fps: FPS, activeId: characters.find(c => !c.hidden)?.id ?? null, clipOf: () => null });
	const playback = { frameCount, filmback, sensorId: filmback.sensorId, cameraAnchorTrack: anchorTrack };
	const cameraAt = frame => {
		const sampled = sampleAt(playback, shotAtFrame(shots, frame), frame).camera;
		if (!sampled) return null;
		const cp = Math.cos(sampled.pitch), position = { ...sampled.pos };
		return { position, lookAt: { x: position.x - Math.sin(sampled.yaw) * cp, y: position.y + Math.sin(sampled.pitch), z: position.z - Math.cos(sampled.yaw) * cp }, focalMm: fovToFocalMm(sampled.fovDeg * DEG, filmback.sensorId, filmback.aspectRatio), sensorId: filmback.sensorId, yaw: sampled.yaw, pitch: sampled.pitch, fovDeg: sampled.fovDeg, rollDeg: sampled.rollDeg ?? 0 };
	};
	const ports = { bounds: ({ entity, frame }) => proxyFigureBounds(entity, placementAt(characters.find(c => c.id === entity.id) ?? entity, frame)) };
	const cameras = {}, framing = {};
	for (const shot of shots) {
		const frames = [...new Set([shot.startFrame, shot.endFrame, ...shot.cameraKeys.map(k => k.frame), ...Array.from({ length: 4 }, () => int(shot.startFrame, shot.endFrame))])].sort((a, b) => a - b);
		cameras[shot.id] = frames.map(frame => { const c = cameraAt(frame); return c && { frame, position: c.position, yaw: c.yaw, pitch: c.pitch, fovDeg: c.fovDeg, rollDeg: c.rollDeg }; });
		const sampled = sampleContactSheetFrames({ startFrame: shot.startFrame, endFrameExclusive: shot.endFrame + 1 }, frameCount);
		const base = { characters, objects, frameCount, filmback, shotDocument: { shots }, camera: cameraAt(shot.startFrame), frame: shot.startFrame };
		const sampling = { ...ports, sampleStateAt: (frame, s) => ({ ...s, frame, camera: cameraAt(frame) ?? s.camera }) };
		const ids = (shot.subjectIds ?? []).filter(id => characters.some(c => c.id === id));
		try { framing[shot.id] = ids.length ? (({ sampledFrames, sampledChecks, issueFrames }) => ({ sampledFrames, sampledChecks, issueFrames }))(sampledFramingChecks(ids, base, sampling, sampled)) : null; } catch (error) { framing[shot.id] = { notMeasured: `${error.code ?? ""} ${error.message}`.trim() }; }
	}
	return { queries: { rest: restQueries, placements: Object.fromEntries(Object.entries(placements).map(([id, rows]) => [id, rows.map(r => r.frame)])), cameras: Object.fromEntries(Object.entries(cameras).map(([id, rows]) => [id, rows.filter(Boolean).map(r => r.frame)])) }, people, rest, placements, boxChecks, cameras, framing };
}

let written = 0;
for (let i = 0; i < COUNT; i++) {
	const project = randomDocument(i);
	const text = JSON.stringify(project, null, 2);
	const read = readProjectDocument(text);
	if (!read.ok) throw new Error(`document ${i}: the Studio's reader refuses it: ${read.reason}`);
	const name = `doc-${String(i).padStart(4, "0")}`;
	writeFileSync(join(outDir, `${name}.cclayproject`), `${text}\n`);
	writeFileSync(join(outDir, `${name}.js.json`), JSON.stringify(measure(project)));
	written += 1;
}
console.log(`${written} documents in ${outDir}`);
