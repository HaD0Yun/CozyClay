import { sampleAt } from "./sample-at.js";
import { shotAtFrame } from "./cuts.js";
import { deriveShot, fovToFocalMm, roundLensMm, SUBJECT_HEIGHT_M } from "./shot.js";

export function sampleCameraReadout({ scene, shots, frame }) {
	const camera = sampleAt(scene, shotAtFrame(shots, frame), frame).camera;
	return camera ? { ...camera, rollDeg: camera.rollDeg ?? 0 } : null;
}

// The lens as readouts write it: to a tenth of a millimetre, dropping arithmetic tails around primes.
const readoutMm = (mm) => roundLensMm(mm) ?? mm;

function cameraReadoutAt({ scene, shots, frame, filmback, subjectAt, fallback }) {
	const camera = sampleCameraReadout({ scene, shots, frame });
	if (!camera) return fallback;
	const subject = subjectAt(shotAtFrame(shots, frame), frame) ?? { x: 0, y: 0, z: 0, rot: 0 };
	const derived = deriveShot(camera.pos, subject, (camera.fovDeg * Math.PI) / 180, SUBJECT_HEIGHT_M, filmback);
	return {
		shot: { ...derived, focalMm: readoutMm(camera.focalMm) },
		transform: { x: camera.pos.x, y: camera.pos.y, z: camera.pos.z, pitch: camera.pitch * 180 / Math.PI, yaw: camera.yaw * 180 / Math.PI, roll: camera.rollDeg },
		camera,
	};
}

// Where no shot covers the frame the camera is the live one: its own lens too, not the prime nearest to it.
export function createCameraReadout({ scene, shots, filmback, subjectAt, fallback: live }) {
	const fallback = live && { ...live, shot: { ...live.shot, focalMm: readoutMm(fovToFocalMm((scene.fovDeg * Math.PI) / 180, filmback?.sensorId, filmback?.aspectRatio)) } };
	return frame => cameraReadoutAt({ scene, shots, frame, filmback, subjectAt, fallback });
}
