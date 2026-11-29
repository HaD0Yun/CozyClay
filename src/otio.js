// The Studio's shot list as an OpenTimelineIO timeline. OTIO files are plain
// JSON, so no OTIO library is needed: the `OTIO_SCHEMA` strings and key order
// are what other editorial tools read, and the committed snapshot
// (test/snapshots/courtyard-cut-list.otio) pins that order.
import { sampleAt } from "./sample-at.js";
import { isEffectivelyHidden } from "./scene-objects.js";
import { usedSensorHeightMm } from "./shot.js";
import { TIMELINE_FRAME_FPS } from "./scenes.js";

const finiteOr = (value, fallback) => (Number.isFinite(value) ? value : fallback);
const stringOr = (value, fallback) => (typeof value === "string" ? value : fallback);
const nonBlank = (value) => (typeof value === "string" && value.trim() ? value.trim() : null);
const sceneOf = (scene) => (scene && typeof scene === "object" ? scene : {});

function rationalTime(value) {
	return { OTIO_SCHEMA: "RationalTime.1", rate: TIMELINE_FRAME_FPS, value };
}

// Every item sits on the timeline by order, so its own range always starts at 0.
function timeRange(duration) {
	return { OTIO_SCHEMA: "TimeRange.1", duration: rationalTime(duration), start_time: rationalTime(0) };
}

// N is one-based, as the user counts shots in the list.
function checkShot(shot, n) {
	if (!shot || !Number.isInteger(shot.startFrame) || !Number.isInteger(shot.endFrame)) {
		throw new TypeError(`Shot ${n} needs integer startFrame/endFrame`);
	}
	if (shot.startFrame < 0 || shot.endFrame < shot.startFrame) {
		throw new RangeError(`Shot ${n} has an invalid frame range`);
	}
}

function charactersOf(scene) {
	if (Array.isArray(scene.characters)) return scene.characters;
	if (Array.isArray(scene.stage?.characters)) return scene.stage.characters;
	return [];
}

function characterBlocking(scene, frame) {
	const kept = charactersOf(scene).filter((character) => character && character.hidden !== true);
	const activeIndex = typeof scene.activeCharacterId === "string"
		? kept.findIndex((character) => character.id === scene.activeCharacterId)
		: 0;
	return kept.map((character, index) => {
		// Only the active character is driven by the scene-level track and motion;
		// the others carry their own.
		const active = index === activeIndex;
		const track = character.subjectTrack ?? (active ? scene.subjectTrack : null) ?? null;
		const motion = character.sessionMotion ?? character.motion ?? (active ? scene.motion : null) ?? null;
		const subject = sampleAt({ frameCount: scene.frameCount, subject: character, subjectTrack: track, motion }, null, frame).subject;
		const sampled = Number.isFinite(subject?.x) && Number.isFinite(subject?.z);
		return {
			kind: "character",
			id: stringOr(character.id, `character-${index + 1}`),
			model: stringOr(character.model, null),
			subject: stringOr(character.subject, null),
			pos: {
				x: finiteOr(sampled ? subject.x : character.x, 0),
				y: finiteOr(character.y, 0),
				z: finiteOr(sampled ? subject.z : character.z, 0),
			},
			yawDeg: finiteOr(character.rot, 0),
			scale: finiteOr(character.scale, 1),
		};
	});
}

function objectBlocking(scene) {
	const objects = Array.isArray(scene.objects) ? scene.objects : [];
	const characters = charactersOf(scene);
	const kept = objects.filter((object) => object && !isEffectivelyHidden(object, objects, characters));
	return kept.map((object, index) => ({
		kind: "object",
		id: stringOr(object.id, `object-${index + 1}`),
		name: stringOr(object.name, null),
		renderer: stringOr(object.renderer, null),
		pos: { x: finiteOr(object.x, 0), y: finiteOr(object.y, 0), z: finiteOr(object.z, 0) },
		rotationDeg: { x: finiteOr(object.rotX, 0), y: finiteOr(object.rot, 0), z: finiteOr(object.rotZ, 0) },
		scale: { x: finiteOr(object.scaleX, 1), y: finiteOr(object.scaleY, 1), z: finiteOr(object.scaleZ, 1) },
	}));
}

function blockingAt(scene, frame) {
	// A caller that already knows the blocking hands it over as is.
	if (Array.isArray(scene.blocking)) return structuredClone(scene.blocking);
	return [...characterBlocking(scene, frame), ...objectBlocking(scene)];
}

/** One machine-readable record of a shot, shared by the OTIO and USD exporters. */
export function shotMetadata(sceneInput, shot) {
	const scene = sceneOf(sceneInput);
	checkShot(shot, 1);
	const camera = sampleAt(scene, shot, shot.startFrame).camera;
	if (!camera) {
		throw new Error(`Shot ${shot.name ?? shot.id ?? 1} has no camera at frame ${shot.startFrame}`);
	}
	return {
		camera,
		lens: {
			focalMm: camera.focalMm,
			sensorId: camera.sensorId,
			verticalApertureMm: usedSensorHeightMm(camera.sensorId, scene.filmback?.aspectRatio),
		},
		range: { startFrame: shot.startFrame, endFrame: shot.endFrame, fps: TIMELINE_FRAME_FPS },
		blocking: blockingAt(scene, shot.startFrame),
	};
}

function gapItem(first, last) {
	return {
		OTIO_SCHEMA: "Gap.1",
		effects: [],
		markers: [],
		enabled: true,
		metadata: {},
		name: `Gap ${first}-${last}`,
		source_range: timeRange(last - first + 1),
	};
}

function clipItem(scene, shot) {
	return {
		OTIO_SCHEMA: "Clip.1",
		effects: [],
		markers: [],
		enabled: true,
		media_reference: { OTIO_SCHEMA: "MissingReference.1", available_range: null, metadata: {}, name: null },
		metadata: { cozyclay: shotMetadata(scene, shot) },
		name: nonBlank(shot.name) ?? "Shot",
		source_range: timeRange(shot.endFrame - shot.startFrame + 1),
	};
}

/** The OTIO Timeline of a shot list, as a plain object. */
export function shotsToOtio(scene, shots, options = {}) {
	const source = sceneOf(scene);
	const list = Array.isArray(shots) ? shots : [];
	list.forEach((shot, index) => checkShot(shot, index + 1));
	const ordered = [...list].sort((a, b) => a.startFrame - b.startFrame);
	const children = [];
	// The first frame not yet covered by a gap or a clip.
	let reached = 0;
	for (const shot of ordered) {
		if (shot.startFrame < reached) {
			throw new RangeError(`Shot ${shot.name ?? shot.id ?? "?"} overlaps an earlier shot`);
		}
		if (shot.startFrame > reached) children.push(gapItem(reached, shot.startFrame - 1));
		children.push(clipItem(source, shot));
		reached = shot.endFrame + 1;
	}
	return {
		OTIO_SCHEMA: "Timeline.1",
		metadata: { cozyclay: { metersPerUnit: 1, upAxis: "Y", fps: TIMELINE_FRAME_FPS, startTimecode: "00:00:00:00" } },
		name: nonBlank(options?.name) ?? nonBlank(source.name) ?? "CozyClay Cut List",
		global_start_time: rationalTime(0),
		tracks: {
			OTIO_SCHEMA: "Stack.1",
			children: [{
				OTIO_SCHEMA: "Track.1",
				children,
				effects: [],
				kind: "Video",
				markers: [],
				enabled: true,
				metadata: {},
				name: "Shots",
				source_range: null,
			}],
			effects: [],
			markers: [],
			enabled: true,
			metadata: {},
			name: "tracks",
			source_range: null,
		},
	};
}

/** The cut list as OTIO JSON text. */
export function serializeOtio(scene, shots, options) {
	return `${JSON.stringify(shotsToOtio(scene, shots, options), null, 2)}\n`;
}
