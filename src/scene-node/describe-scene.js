import { poseFrames } from "../motion/fix-key-edits.js";
import { mergedStretch } from "./merged-motion.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { DEFAULT_SENSOR_FORMAT } from "../shot.js";
import { sameJson } from "../same-json.js";
import { fromModule, handEdits } from "./source-update.js";

const DEFAULT_COLORS = { empty: "#ffffff", cutout: "#ffffff", mesh: "#c49a6c", effect: "#7fd4f0", light: "#ffd38a" };
const round3 = n => Math.round(n * 1000) / 1000;

function samplePencilPoints(points, limit = 32) {
	if (!Array.isArray(points) || !points.length) return [];
	const round = pt => pt.map(round3);
	if (points.length <= limit) return points.map(round);
	const out = [];
	const step = (points.length - 1) / (limit - 1);
	for (let i = 0; i < limit; i++) out.push(round(points[Math.round(i * step)]));
	return out;
}

export const pencilOf = ({ pencil }) => pencil.length
	? { pencil: pencil.map(({ id, color, points, on }) => ({ id, color, ...(on ? { on: on.at[0] } : {}), points: samplePencilPoints(points) })) }
	: {};

const jointsOf = body => [...body.chains.keys(), ...body.fkJoints.keys()];
const keyFrames = (row, body) => poseFrames(row.poseKeys?.[body.place] ?? []);
/** The joints the user can pose in this object, and where they did. An object can hold several people. */
function bodiesOf(row, bodies) {
	if (!bodies.length) return {};
	const describeBody = body => ({ joints: jointsOf(body), ...(keyFrames(row, body).length ? { poseKeys: keyFrames(row, body) } : {}),
		...(row.poseMotion?.[body.place] ? { posedMotion: Object.values(mergedStretch(row.poseMotion[body.place])) } : {}) });
	return bodies.length === 1 ? describeBody(bodies[0]) : { bodies: bodies.map(body => ({ name: body.name, ...describeBody(body) })) };
}

function describeObject(row, fields, isSource, bodies) {
	const kind = row.renderer ?? "empty";
	const defaultColor = DEFAULT_COLORS[kind] ?? "#c2c6c8";
	return {
		id: row.id, name: row.name, position: [row.x, row.y, row.z].map(round3),
		...(row.hidden ? { hidden: true } : {}),
		...(row.rotX || row.rot || row.rotZ ? { rotation: [row.rotX, row.rot, row.rotZ] } : {}),
		...(row.scaleX !== 1 || row.scaleY !== 1 || row.scaleZ !== 1 ? { scale: [row.scaleX, row.scaleY, row.scaleZ] } : {}),
		...(kind !== "empty" || !isSource ? { kind } : {}),
		...(row.color && row.color.toLowerCase() !== defaultColor ? { color: row.color } : {}),
		...(row.parent != null ? { parent: row.parent } : {}),
		...(row.attach != null ? { attach: row.attach } : {}),
		...(row.opacity != null && row.opacity < 1 ? { opacity: row.opacity } : {}),
		...(row.material && row.material !== "clay" ? { material: row.material } : {}),
		...(row.finish ? { finish: row.finish } : {}),
		...(row.glow ? { glow: row.glow } : {}),
		...(kind === "text" && row.text ? { text: row.text.value } : {}),
		...(kind === "light" && row.light ? { light: { type: row.light.type, intensity: row.light.intensity, color: row.light.color } } : {}),
		...(kind === "effect" && row.effect ? { effect: row.effect.preset } : {}),
		...bodiesOf(row, bodies.filter(body => body.owner === row.id)),
		...(fields.get(row.id)?.length ? { byHand: fields.get(row.id) } : {}),
	};
}

function describeCharacter(row) {
	const subject = typeof row.subject === "string" ? row.subject.trim() : "";
	const suffix = String(row.id ?? "").replace(/^(char|character)-/, "");
	const label = row.model === "proxy-figure" ? "Capsule figure" : (row.rigImport?.name ?? "Figure");
	const keys = row.ikEdits?.keys ?? [];
	return {
		id: row.id, name: subject || `${label} ${suffix}`.trim(),
		position: [row.x ?? 0, row.y ?? 0, row.z ?? 0], poseKeys: keys.length,
		...(row.rot ? { rot: row.rot } : {}),
		...(row.scale !== undefined && row.scale !== 1 ? { scale: row.scale } : {}),
		...(row.model && row.model !== "x-bot-tpose" ? { model: row.model } : {}),
		...(row.posture && row.posture !== "stand" ? { posture: row.posture } : {}),
		...(row.hidden ? { hidden: true } : {}),
		...(row.parent != null ? { parent: row.parent } : {}),
		...(row.tint ? { tint: row.tint } : {}),
		...(row.identityImage ? { reference: true } : {}),
		...(keys.length ? { keyFrames: keys.map(k => k.frame) } : {}),
	};
}

function describeCut(shot, isByHand, detailedKeys) {
	const ks = shot.cameraKeys ?? [];
	const fov = ks.find(k => Number.isFinite(k.framing?.fovDeg))?.framing.fovDeg;
	const rail = shot.camera?.cameraRail;
	return {
		id: shot.id, name: shot.name, ...(isByHand ? { byHand: true } : {}),
		start: shot.startFrame, end: shot.endFrame,
		...(ks.length ? { keys: detailedKeys && ks.length <= 16 ? ks.map(k => ({ id: k.id, frame: k.frame })) : ks.length } : {}),
		...(fov !== undefined ? { fovDeg: Math.round(fov * 100) / 100 } : {}),
		...(rail?.length ? { rail: true, railPoints: rail.length <= 24 ? rail.map(p => [round3(p.x), round3(p.z)]) : rail.length } : {}),
		...(shot.camera?.focalMm ? { focalMm: Math.round(shot.camera.focalMm * 100) / 100 } : {}),
		...(shot.camera?.mode === "follow" ? { mode: "follow" } : {}),
		...(shot.optics ? { optics: shot.optics } : {}),
		...(shot.review ? { review: shot.review } : {}),
	};
}

export function describe(view) {
	const frame = playbackFrame();
	const currentError = view.source?.runtimeErrors?.current();
	const runtimeError = currentError && (currentError.frame === undefined || currentError.frame === frame) ? currentError : null;
	const module = view.source?.template.scenes[0], own = module?.shotDocument.shots ?? [];
	const byHand = view.source ? view.shots.filter(shot => !fromModule(shot, own)) : [];
	const { fields, removed } = handEdits(view.sceneObjects, module?.objects ?? []);
	const bodies = view.source?.figures?.list ?? [];
	const notes = [
		!view.source && "The user has a scene open that is not in the module, for example from a .cclayproject of CozyClay 3. Change it with scene_control and look at it with scene_capture. scene_read, scene_edit and scene_write only reach the module, which is not shown. File > Save in the editor keeps the changes: ask the user to do it.",
		view.sceneObjects.some(row => row.poseKeys || row.poseMotion) && "The user posed the joints of objects with poseKeys, and merged such keys into the movement of those with posedMotion [first frame, last frame]. Both go on top of the module's own pose and stay when it changes, as long as the joints keep their names and places in the body.",
		byHand.length && "Cuts marked byHand were made or changed in the editor. Their frames show that camera and not the module's. scene_control with shot.reset puts the module's cuts and camera back.",
		[...fields.values()].some(list => list.length) && "The fields in an object's byHand were set in the editor and stay as they are when the module changes them; rotation and scale come on top of the module's. object.reset {id} gives them back to the module.",
		removed.length && "The user removed the objects in removedByHand: they are in the module and are not drawn. object.reset {id} brings one back.",
	].filter(Boolean);
	return {
		active: !!view.source, title: view.projectName, sceneId: view.activeSceneId,
		...(view.scenes?.length > 1 ? { scenes: view.scenes.map(({ id, name }) => ({ id, name })) } : {}),
		frame, frames: view.tlFrameCount, fps: view.tlFps, selected: view.selectedHierarchyId,
		shotAspect: view.shotAspectKey ?? "16:9",
		...(view.sensorId && view.sensorId !== DEFAULT_SENSOR_FORMAT ? { sensorId: view.sensorId } : {}),
		...(view.floor ? { floor: true } : {}),
		...(view.gridView ? { gridView: true } : {}),
		...(typeof view.environment === "string" && view.environment.trim() ? { environment: view.environment.trim() } : {}),
		...(typeof view.style === "string" && view.style.trim() ? { style: view.style.trim() } : {}),
		...(typeof view.environmentImage === "string" && view.environmentImage.startsWith("data:image/") ? { environmentReference: true } : {}),
		...(!view.source && view.lighting?.preset && view.lighting.preset !== "studio" ? { lighting: view.lighting.preset } : {}),
		...(view.guideMode && view.guideMode !== "off" ? { guideMode: view.guideMode } : {}),
		...(view.partColoursEnabled ? { partColours: view.partColoursMode } : {}),
		...(view.autoColor ? { autoColor: true } : {}),
		...(view.lookThroughShot ? { lookThroughShot: true } : {}),
		objects: view.sceneObjects.map(row => describeObject(row, fields, !!view.source?.instances?.bindingFor?.(row), bodies)),
		...(removed.length ? { removedByHand: removed } : {}),
		characters: view.characters.map(describeCharacter),
		cuts: view.shots.map(shot => describeCut(shot, byHand.includes(shot), view.shots.length <= 24)),
		...(notes.length ? { note: notes.join(" ") } : {}),
		...pencilOf(view),
		...(runtimeError ? { error: runtimeError.error, ...(runtimeError.sourceAt ? { sourceAt: runtimeError.sourceAt } : {}) } : {}),
	};
}

function diffById(before = [], after = []) {
	const prev = new Map(before.map(row => [row.id, row]));
	const next = new Map(after.map(row => [row.id, row]));
	const touched = after.filter(row => !prev.has(row.id) || !sameJson(prev.get(row.id), row));
	const removed = before.filter(row => !next.has(row.id)).map(row => row.id);
	return { touched, removed };
}

export function describeDelta(before, after, steps) {
	// Scenes of one project can use the same IDs, so another scene is told in full.
	if (before.sceneId !== after.sceneId) return after;
	const delta = {};
	const scalars = ["frame", "frames", "selected", "shotAspect", "sensorId", "floor", "gridView", "environment", "style", "environmentReference", "lighting", "guideMode", "partColours", "autoColor", "lookThroughShot", "note", "removedByHand", "pencil"];
	for (const k of scalars) {
		if (!sameJson(before[k], after[k]) && after[k] !== undefined) delta[k] = after[k];
	}
	if (steps.some(s => s.action === "playhead")) delta.frame = after.frame;
	const objs = diffById(before.objects, after.objects);
	if (objs.touched.length) delta.objects = objs.touched;
	if (objs.removed.length) delta.removedObjects = objs.removed;
	const chars = diffById(before.characters, after.characters);
	if (chars.touched.length) delta.characters = chars.touched;
	if (chars.removed.length) delta.removedCharacters = chars.removed;
	const cuts = diffById(before.cuts, after.cuts);
	if (cuts.touched.length || cuts.removed.length) delta.cuts = cuts.touched;
	if (cuts.removed.length) delta.removedCuts = cuts.removed;
	return delta;
}
