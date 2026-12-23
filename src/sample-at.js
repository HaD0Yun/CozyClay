// Pure playback sampling boundary of the Studio.
// Renderers apply the returned state and never advance it themselves:
// a frame is an address, so sampling the same frame twice gives equal results.
import { createCameraBlock } from "./camera-block.js";
import { railCameraOwner, resolveRailSchedule, isRailUsable, RAIL_OWNER_KEYS, RAIL_OWNER_RAIL, RAIL_SCHEDULE_TOO_SHORT } from "./camera-rail-schedule.js";
import { cameraMoveAt } from "./camera-move.js";
import { DEFAULT_SENSOR_FORMAT, SENSOR_FORMATS, fovToFocalMm } from "./shot.js";

const clamp = (value, min, max) => Math.max(min, Math.min(value, max));
const cleanZero = (value) => (Math.abs(value) < 1e-12 ? 0 : value);

function copyPoint(point) {
	if (!point) return null;
	return { x: point.x, z: point.z };
}

// One camera shape for every render and export consumer; integrator-only
// fields of the input never leak into it.
function sharedCamera(camera, scene) {
	if (!camera?.pos) return null;
	const source = scene ?? {};
	const requestedSensor = camera.sensorId ?? source.sensorId ?? source.filmback?.sensorId;
	const format = SENSOR_FORMATS[requestedSensor] ?? SENSOR_FORMATS[DEFAULT_SENSOR_FORMAT];
	const sensorId = format.id;
	const fovDeg = Number.isFinite(camera.fovDeg)
		? camera.fovDeg
		: Number.isFinite(source.fovDeg) ? source.fovDeg : 45;
	const focalMm = Number.isFinite(camera.focalMm)
		? camera.focalMm
		: fovToFocalMm(fovDeg * Math.PI / 180, sensorId, source.filmback?.aspectRatio);
	const shared = {
		pos: { x: camera.pos.x, y: camera.pos.y, z: camera.pos.z },
		yaw: camera.yaw,
		pitch: camera.pitch,
		fovDeg,
		focalMm,
		sensorId,
	};
	if (camera.rollDeg) shared.rollDeg = camera.rollDeg;
	return shared;
}

function pointOnTrack(track, frame) {
	if (!Array.isArray(track) || track.length === 0) return null;
	const last = track.length - 1;
	const at = clamp(frame, 0, last);
	const lo = Math.floor(at);
	const hi = Math.min(lo + 1, last);
	const weight = at - lo;
	if (!track[lo]) return null;
	if (!weight) return copyPoint(track[lo]);
	if (!track[hi]) return null;
	return {
		x: track[lo].x + (track[hi].x - track[lo].x) * weight,
		z: track[lo].z + (track[hi].z - track[lo].z) * weight,
	};
}

// The subject's ground point from the clip's root channel (x, y, z per frame),
// placed at the clip's anchor and turned by its rotation.
function rootAt(motion, frame) {
	if (!motion?.rootPos || !Number.isFinite(motion.frames) || motion.frames < 1) return null;
	const last = motion.frames - 1;
	const root = motion.rootPos;
	const rootChannel = (at, offset) => {
		const lo = Math.floor(at);
		const hi = Math.min(lo + 1, last);
		return root[lo * 3 + offset] + (root[hi * 3 + offset] - root[lo * 3 + offset]) * (at - lo);
	};
	const at = clamp(frame, 0, last);
	const anchorFrame = clamp(Number.isFinite(motion.anchorFrame) ? motion.anchorFrame : 0, 0, last);
	const dx = rootChannel(at, 0) - rootChannel(anchorFrame, 0);
	const dz = rootChannel(at, 2) - rootChannel(anchorFrame, 2);
	const rad = (motion.rotationDeg ?? 0) * Math.PI / 180;
	const cos = Math.cos(rad);
	const sin = Math.sin(rad);
	return {
		x: cleanZero(dx * cos + dz * sin) + (motion.anchorX ?? 0),
		z: cleanZero(-dx * sin + dz * cos) + (motion.anchorZ ?? 0),
	};
}

function cameraOnTrack(track, frame, scene) {
	if (!Array.isArray(track) || track.length === 0) return null;
	const index = clamp(Math.round(frame), 0, track.length - 1);
	return sharedCamera(track[index], scene);
}

/**
 * Full playback state for one absolute timeline frame.
 * Reads `scene` and `shot` only; every returned object is freshly owned.
 * @param {object} scene runtime scene envelope
 * @param {object|null} shot optional shot whose camera is sampled
 * @param {number} frame absolute timeline frame (fractions are kept)
 * @returns {{ frame: number, motionFrame: number, subject: {x:number,z:number}|null, camera: object|null }}
 */
export function sampleAt(scene, shot, frame) {
	const source = scene && typeof scene === "object" ? scene : {};
	const trackLength = source.subjectTrack?.length ?? source.cameraTrack?.length ?? 1;
	const maxFrame = Number.isFinite(source.frameCount)
		? Math.max(0, Math.round(source.frameCount) - 1)
		: Math.max(0, trackLength - 1);
	const sampledFrame = clamp(Number.isFinite(frame) ? frame : 0, 0, maxFrame);
	const subject = pointOnTrack(source.subjectTrack, sampledFrame)
		?? rootAt(source.motion, sampledFrame)
		?? copyPoint(source.subject);
	let camera = null;
	if (shot) {
		// The document boundary owns validation and cloning of the dense take.
		// Sampling must not copy a whole recording for every addressed frame.
		const { aimTake, ...instruction } = shot.camera ?? {};
		const block = createCameraBlock(instruction);
		const keyedCamera = () => sharedCamera(cameraMoveAt(
			shot.cameraKeys,
			// The subject where it stands at each key of the move, not frame by frame (#1392).
			source.cameraAnchorTrack ? (at) => pointOnTrack(source.cameraAnchorTrack, at) ?? { x: 0, z: 0 } : source.cameraAnchor ?? source.subject ?? { x: 0, z: 0 },
			sampledFrame,
			source.filmback,
		), source);
		if (block.mode === "keys") {
			camera = keyedCamera();
		} else if (block.mode === "rail") {
			const startFrame = Number.isFinite(shot.startFrame) ? shot.startFrame : 0;
			const frameCount = Number.isFinite(shot.endFrame)
				? Math.max(0, Math.round(shot.endFrame - startFrame) + 1)
				: maxFrame + 1;
			const schedule = resolveRailSchedule({
				railFollow: block.railFollow,
				cameraRail: block.cameraRail,
				frameCount,
			});
			const owner = railCameraOwner({
				followEnabled: true,
				railUsable: isRailUsable(block.cameraRail),
				schedule,
				frame: sampledFrame - startFrame,
			});
			camera = owner === RAIL_OWNER_KEYS
				? keyedCamera() ?? cameraOnTrack(source.cameraTrack, sampledFrame, source)
				: cameraOnTrack(source.cameraTrack, sampledFrame, source);
			const aim = aimTake?.samples?.[Math.round(sampledFrame - startFrame) - aimTake.startFrame];
			// A cut can retain fewer frames than a newly authored rail requires.
			const retainedTake = schedule.kind === RAIL_SCHEDULE_TOO_SHORT && block.railFollow?.mode !== "off";
			if (camera && (owner === RAIL_OWNER_RAIL || retainedTake) && aim) camera = { ...camera, yaw: aim.yaw, pitch: aim.pitch };
		} else {
			camera = cameraOnTrack(source.cameraTrack, sampledFrame, source);
		}
	}
	const motionFrames = source.motion?.frames;
	const roundedFrame = Math.round(sampledFrame);
	const motionFrame = motionFrames > 0 ? clamp(roundedFrame, 0, motionFrames - 1) : roundedFrame;
	return {
		frame: sampledFrame,
		motionFrame,
		subject,
		camera,
	};
}
