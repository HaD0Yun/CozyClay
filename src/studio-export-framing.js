// What the export camera shows of a take (verify_result motion, exportFraming): at each sampled frame
// the camera the export renders there (ports.sampleStateAt: the shot's camera where a shot covers the
// frame, else the Studio camera as it stands), and through it the character's joints (as motion.sample
// reads them) and the take's objects (moved by the take's tracks, object-travel.js), projected as
// frame_shot projects a subject (studio-agent-commands.js projectSubject). Measurements, not verdicts:
// how much of the character and of each object is inside the frame, and over which sampled frames a
// part (head, hands, feet) or an object (the outline of each of its bodies) is cut or out. Frames are
// absolute timeline frames; a span joins consecutive samples ([first, last] sampled frame). The outline and the landing
// are the kernel's (crate cc-measure page_facts.rs export_outline, export_landing), as projectSubject's projection is; so are
// the joints, the sampled frames, the spans and the summary of the landings (export_joints, export_sample_frames,
// sample_spans, export_summary). This module gathers what the other modules give and hands it over.
import { aimOf, factCall } from "./kernel/facts-call.js";
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { entityWorldBounds } from "./studio-agent-commands.js";
import { focalMmToFov, SENSOR_FORMATS } from "./shot.js";
import { shotAtFrame } from "./kernel/camera-kernel.js";
import { sceneObjectsAt } from "./kernel/camera-kernel.js";
import { descendantsOf, isEmptyObject } from "./kernel/doc-store.js";
import { skeletonFor } from "./kernel/rig-kernel.js";
import { bodyScale } from "./lowvis/studio/figure.js";

const SAMPLES = 24, TAKE_SCHEMA = "cozyclay.take.v3", BARE_OBJECT = /^object:(.+?)(\.(?:center|top|base))?$/s;
const PARTS = Object.freeze({ head: ["Head", "HeadTop_End"], hand_l: ["LeftHand", "LeftHandMiddle4", "LeftHandIndex4"], hand_r: ["RightHand", "RightHandMiddle4", "RightHandIndex4"],
	foot_l: ["LeftFoot", "LeftToe_End"], foot_r: ["RightFoot", "RightToe_End"] });

/** Up to n frames spread evenly over [lo, hi], both ends included. */
export const exportSampleFrames = (lo, hi, n = SAMPLES) => factCall("measure.exportSampleFrames", { lo, hi, n });

/** [[first, last], ...] of the sampled frames whose flag is set, consecutive samples joined. */
export const sampleSpans = (frames, flags) => factCall("measure.sampleSpans", { frames, flags: flags.map(Boolean) });

/** World joint positions of a v3 take at each timeline frame of `frames`, in take bone order (motion.sample's reading:
 *  the take's skeleton at the character's place, turn and scale as they are now); a joint fk sets no point for is null. */
function jointsAt(sk, take, frames, character) {
	return factCall("measure.exportJoints", { model: sk.model, frames, frameCount: take.frameCount, bones: take.bones.length, rot: Array.from(take.rot), hips: Array.from(take.hips),
		character: { x: character.x, y: character.y, z: character.z, rot: character.rot }, size: bodyScale(character) });
}

/** Scene object ids a spec names: spec.objects keys, object:<id> refs and any string value that is an object id. */
export function takeObjectIds(spec, objects) {
	const known = new Set(objects.map(o => o.id)), ids = new Set(Object.keys(spec?.objects ?? {}).filter(id => known.has(id)));
	const walk = value => {
		if (typeof value === "string") { const id = BARE_OBJECT.exec(value)?.[1] ?? value; if (known.has(id)) ids.add(id); }
		else if (Array.isArray(value)) value.forEach(walk);
		else if (value && typeof value === "object") Object.values(value).forEach(walk);
	};
	walk(spec);
	return [...ids];
}

/** How a set of world points lands in the camera: { behind, cut, fraction (of its screen box inside the frame), screenFraction }. */
const landing = (points, view) => factCall("measure.exportLanding", { points, camera: aimOf(view.camera), fov: view.fov, aspect: view.aspect });
const corners = box => [box.min.x, box.max.x].flatMap(x => [box.min.y, box.max.y].flatMap(y => [box.min.z, box.max.z].map(z => ({ x, y, z }))));
/** World points outlining a body as drawn at its posed record: rims for the round primitives, so a disc seen face on is
 * not measured by the corners of its box; box corners otherwise; an attached or routed body's world box corners. */
function bodyPoints(object, state, ports) {
	if (object.attach || object.path || !object.footprint) { const box = entityWorldBounds(object, state, { bounds: ports.bounds }); return box ? corners(box) : []; }
	const { renderer, x, y, z, rotX, rot, rotZ, scaleX, scaleY, scaleZ, height, footprint } = object;
	return factCall("measure.exportOutline", { object: { renderer, x, y, z, rotX, rot, rotZ, scaleX, scaleY, scaleZ, height, footprint: { width: footprint.width, depth: footprint.depth } } });
}

/**
 * exportFraming for one character's installed v3 take. scene: the binding's command state (objects,
 * characters, camera, filmback, shotDocument); ports: { sampleStateAt, bounds }; range: verify_result's
 * range ("whole_clip" or { startFrame, endFrameExclusive }).
 */
export function exportFraming({ character, take, scene, ports, range }) {
	const sensorId = scene.filmback?.sensorId, aspect = scene.filmback?.aspectRatio;
	if (!SENSOR_FORMATS[sensorId] || !(aspect > 0)) throw new StudioProtocolError("TARGET_NOT_READY", "The shot camera and filmback must be available.");
	if (typeof ports.sampleStateAt !== "function") throw new StudioProtocolError("CAPABILITY_MISSING", "This editor cannot sample the export camera at timeline frames.");
	const sk = skeletonFor(take.rig ?? character.model), last = take.frameCount - 1;
	const lo = range && range !== "whole_clip" ? Math.max(0, range.startFrame) : 0, hi = range && range !== "whole_clip" ? Math.min(last, range.endFrameExclusive - 1) : last;
	const frames = exportSampleFrames(lo, hi), shots = scene.shotDocument?.shots ?? [];
	const tracks = new Map(Object.entries(take.objects ?? {}).map(([id, track]) => [id, { frameCount: take.frameCount, characterId: character.id, ...track }]));
	const objectIds = takeObjectIds(take.spec, scene.objects), partIndex = Object.fromEntries(Object.entries(PARTS).map(([part, bones]) => [part, bones.map(b => sk.index[b]).filter(i => i !== undefined)]));
	const shotIds = new Set(), sources = new Set(), body = [], parts = Object.fromEntries(Object.keys(PARTS).map(p => [p, []])), objects = objectIds.map(() => []);
	const posedJoints = jointsAt(sk, take, frames, character);
	for (const [sample, frame] of frames.entries()) {
		const sampled = ports.sampleStateAt(frame, scene), camera = sampled?.camera ?? scene.camera;
		if (!camera) throw new StudioProtocolError("TARGET_NOT_READY", "The shot camera must be available.");
		const shot = shotAtFrame(shots, frame);
		if (shot) shotIds.add(shot.id);
		sources.add(shot ? "shot" : "studio");
		const view = { camera, fov: focalMmToFov(camera.focalMm, sensorId, aspect), aspect };
		const joints = posedJoints[sample].map(([x, y, z]) => ({ x, y, z }));
		body.push(landing(joints, view));
		for (const [part, index] of Object.entries(partIndex)) parts[part].push(landing(index.map(i => joints[i]), view));
		const posed = sceneObjectsAt(scene.objects, frame, { frameCount: take.frameCount, fps: 24, objectTracks: tracks }), state = { ...scene, objects: posed, frame };
		objectIds.forEach((id, k) => {
			const object = posed.find(o => o.id === id), bodies = object && (isEmptyObject(object) ? descendantsOf(posed, id).filter(o => !isEmptyObject(o)) : [object]);
			const points = (bodies ?? []).filter(o => !o.hidden).flatMap(o => bodyPoints(o, state, ports));
			objects[k].push(points.length ? landing(points, view) : null);
		});
	}
	// the spans, the least shares and the screen fractions (crate cc-measure page_facts.rs export_summary)
	return factCall("measure.exportSummary", { characterId: character.id, camera: sources.size === 1 ? [...sources][0] : "mixed", shotIds: [...shotIds], frames, body, parts,
		objects: objectIds.map((id, k) => ({ id, name: scene.objects.find(o => o.id === id)?.name ?? id, rows: objects[k] })) });
}

/** verify_result motion: result.exportFraming for every subject character with an installed v3 take (one: the row itself). */
export function exportFramingInto(result, { args, s, receipt, scene, ports }) {
	const rows = [];
	for (const id of (args.targets ?? receipt?.affectedIds ?? []).filter(id => s.characters.some(c => c.id === id))) {
		const take = s.targets.get(id)?.motion, character = s.characters.find(c => c.id === id);
		if (take?.schema !== TAKE_SCHEMA || !take.rot || !take.hips) continue;
		// what could not be measured says why in its own row, beside the motion check's reasons
		try { rows.push(exportFraming({ character, take, scene, ports, range: args.range })); }
		catch (error) { rows.push({ character: { id }, reason: String(error?.message ?? error) }); }
	}
	if (rows.length) result.exportFraming = rows.length === 1 ? rows[0] : rows;
}
