import { aimAngles } from "../camera-follow.js";
import { headFromLook } from "../camera-rail-head.js";
import { CAMERA_PRESETS, cameraPresetFraming } from "../camera-move.js";
import { PRESETS } from "../stage-startup-defaults.js";

export function presetFraming(key, target, filmback) {
	if (CAMERA_PRESETS[key]) {
		const framed = cameraPresetFraming(key, target, filmback);
		return framed && { pos: framed.pos, yaw: framed.yaw, pitch: framed.pitch, fovDeg: framed.fovDeg, cameraPresetId: key, presetKey: null };
	}
	const p = PRESETS[key];
	if (!p) return null;
	const az = (p.azimuth * Math.PI) / 180, el = (p.elevation * Math.PI) / 180;
	const horizontal = p.distance * Math.cos(el), targetY = target.fromObject ? target.y : p.targetY;
	const pos = {
		x: target.x + horizontal * Math.sin(az),
		y: p.height ?? Math.max(targetY + p.distance * Math.sin(el), 0.15),
		z: target.z + horizontal * Math.cos(az),
	};
	const { yaw, pitch } = aimAngles(pos, { x: target.x, y: targetY, z: target.z });
	return { pos, yaw, pitch, fovDeg: p.fov, cameraPresetId: null, presetKey: key };
}

export function boundFraming(target, radius, fovDeg, presetKey = "medium") {
	const p = PRESETS[presetKey] ?? PRESETS.medium;
	const az = (p.azimuth * Math.PI) / 180, el = (p.elevation * Math.PI) / 180;
	const distance = Math.max((radius * 1.4) / Math.max(Math.tan((fovDeg * Math.PI) / 360), 0.1), radius * 1.6 + 0.5);
	const horizontal = distance * Math.cos(el);
	const pos = {
		x: target.x + horizontal * Math.sin(az),
		y: Math.max(target.y + distance * Math.sin(el), 0.15),
		z: target.z + horizontal * Math.cos(az),
	};
	const { yaw, pitch } = aimAngles(pos, target);
	return { pos, yaw, pitch };
}

export function shiftRailPatch(camera, delta, turned, shown, lookAngles) {
	const cameraRail = camera.cameraRail.map((point) => ({ x: point.x + delta.x, z: point.z + delta.z }));
	const craneHeight = camera.craneHeight?.points && Math.abs(delta.y) > 1e-6
		? { points: camera.craneHeight.points.map((point) => ({ ...point, height: Math.max(0.1, point.height + delta.y) })) }
		: undefined;
	const head = turned ? headFromLook(shown.head, shown.camera, lookAngles) : undefined;
	return { cameraRail, ...(craneHeight ? { craneHeight } : {}), ...(head !== undefined ? { head } : {}) };
}
