// Cut-list export to OpenTimelineIO. OTIO files are plain JSON, so this
// module needs no OTIO library: the OTIO_SCHEMA names are the wire contract.

import { isEffectivelyHidden } from "./scene-objects.js";
import { sampleAt } from "./sample-at.js";
import { TIMELINE_FRAME_FPS } from "./scenes.js";
import { usedSensorHeightMm } from "./shot.js";

const OTIO_TIMELINE_FPS = TIMELINE_FRAME_FPS;
const OTIO_START_TIMECODE = "00:00:00:00";

function finiteOr(value, fallback) {
	return Number.isFinite(value) ? value : fallback;
}

function stringOrNull(value) {
	return typeof value === "string" ? value : null;
}

function trimmedName(value) {
	return typeof value === "string" && value.trim() ? value.trim() : null;
}

function characterEntry(scene, character, index, frame) {
	const isActive = scene.activeCharacterId
		? character.id === scene.activeCharacterId
		: index === 0;
	const sample = sampleAt({
		frameCount: scene.frameCount,
		subject: character,
		subjectTrack: character.subjectTrack ?? (isActive ? scene.subjectTrack : null) ?? null,
		motion: character.sessionMotion ?? character.motion ?? (isActive ? scene.motion : null) ?? null,
	}, null, frame).subject;
	const sampled = sample && Number.isFinite(sample.x) && Number.isFinite(sample.z);
	return {
		kind: "character",
		id: typeof character.id === "string" ? character.id : `character-${index + 1}`,
		model: stringOrNull(character.model),
		subject: stringOrNull(character.subject),
		pos: {
			x: sampled ? sample.x : finiteOr(character.x, 0),
			y: finiteOr(character.y, 0),
			z: sampled ? sample.z : finiteOr(character.z, 0),
		},
		yawDeg: finiteOr(character.rot, 0),
		scale: finiteOr(character.scale, 1),
	};
}

function objectEntry(object, index) {
	return {
		kind: "object",
		id: typeof object.id === "string" ? object.id : `object-${index + 1}`,
		name: stringOrNull(object.name),
		renderer: stringOrNull(object.renderer),
		pos: { x: finiteOr(object.x, 0), y: finiteOr(object.y, 0), z: finiteOr(object.z, 0) },
		rotationDeg: { x: finiteOr(object.rotX, 0), y: finiteOr(object.rot, 0), z: finiteOr(object.rotZ, 0) },
		scale: { x: finiteOr(object.scaleX, 1), y: finiteOr(object.scaleY, 1), z: finiteOr(object.scaleZ, 1) },
	};
}

function blockingAt(scene, frame) {
	if (Array.isArray(scene.blocking)) return JSON.parse(JSON.stringify(scene.blocking));
	const characters = Array.isArray(scene.characters)
		? scene.characters
		: Array.isArray(scene.stage?.characters) ? scene.stage.characters : [];
	const objects = Array.isArray(scene.objects) ? scene.objects : [];
	const cast = characters
		.filter((character) => character && character.hidden !== true)
		.map((character, index) => characterEntry(scene, character, index, frame));
	const props = objects
		.filter((object) => object && !isEffectivelyHidden(object, objects, characters))
		.map((object, index) => objectEntry(object, index));
	return [...cast, ...props];
}

function validShot(shot, index) {
	if (!shot || !Number.isInteger(shot.startFrame) || !Number.isInteger(shot.endFrame)) {
		throw new TypeError(`Shot ${index + 1} needs integer startFrame/endFrame`);
	}
	if (shot.startFrame < 0 || shot.endFrame < shot.startFrame) {
		throw new RangeError(`Shot ${index + 1} has an invalid frame range`);
	}
	return shot;
}

/**
 * One shared, machine-readable record of a shot for editorial and package
 * exporters. The camera is sampled at the shot's inclusive start frame and
 * keeps sampleAt's exact { pos, yaw, pitch, fovDeg, focalMm, sensorId }
 * contract: it is that single sample, not an animation.
 */
export function shotMetadata(scene, shot) {
	const source = scene && typeof scene === "object" ? scene : {};
	validShot(shot, 0);
	const camera = sampleAt(source, shot, shot.startFrame).camera;
	if (!camera) {
		throw new Error(`Shot ${shot.name ?? shot.id ?? 1} has no camera at frame ${shot.startFrame}`);
	}
	return {
		camera,
		lens: {
			focalMm: camera.focalMm,
			sensorId: camera.sensorId,
			verticalApertureMm: usedSensorHeightMm(camera.sensorId, source.filmback?.aspectRatio),
		},
		range: { startFrame: shot.startFrame, endFrame: shot.endFrame, fps: OTIO_TIMELINE_FPS },
		blocking: blockingAt(source, shot.startFrame),
	};
}

function rationalTime(value) {
	return { OTIO_SCHEMA: "RationalTime.1", rate: OTIO_TIMELINE_FPS, value };
}

function timeRange(startFrame, durationFrames) {
	return {
		OTIO_SCHEMA: "TimeRange.1",
		duration: rationalTime(durationFrames),
		start_time: rationalTime(startFrame),
	};
}

function gapItem(start, duration) {
	return {
		OTIO_SCHEMA: "Gap.1",
		effects: [],
		markers: [],
		enabled: true,
		metadata: {},
		name: `Gap ${start}-${start + duration - 1}`,
		source_range: timeRange(0, duration),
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
		name: trimmedName(shot.name) ?? "Shot",
		source_range: timeRange(0, shot.endFrame - shot.startFrame + 1),
	};
}

/** Convert Shot cards into an OTIO Timeline with one video track. */
export function shotsToOtio(scene, shots, { name } = {}) {
	const source = scene && typeof scene === "object" ? scene : {};
	const list = Array.isArray(shots) ? shots : [];
	const ordered = list
		.map((shot, index) => validShot(shot, index))
		.slice()
		.sort((a, b) => a.startFrame - b.startFrame);
	const children = [];
	let cursor = 0;
	for (const shot of ordered) {
		if (shot.startFrame < cursor) {
			throw new RangeError(`Shot ${shot.name ?? shot.id ?? "?"} overlaps an earlier shot`);
		}
		if (shot.startFrame > cursor) children.push(gapItem(cursor, shot.startFrame - cursor));
		children.push(clipItem(source, shot));
		cursor = shot.endFrame + 1;
	}
	return {
		OTIO_SCHEMA: "Timeline.1",
		metadata: {
			cozyclay: {
				metersPerUnit: 1,
				upAxis: "Y",
				fps: OTIO_TIMELINE_FPS,
				startTimecode: OTIO_START_TIMECODE,
			},
		},
		name: trimmedName(name) ?? trimmedName(source.name) ?? "CozyClay Cut List",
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

export function serializeOtio(scene, shots, options) {
	return `${JSON.stringify(shotsToOtio(scene, shots, options), null, 2)}\n`;
}
