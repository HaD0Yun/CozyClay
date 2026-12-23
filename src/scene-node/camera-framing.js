import { aimAngles } from "../camera-follow.js";
import { headFromLook } from "../camera-rail-head.js";
import { CAMERA_PRESETS, cameraPresetFraming } from "../camera-move.js";
import { PRESETS } from "../stage-startup-defaults.js";

const spread = rows => {
	const target = { x: 0, y: 0, z: 0 };
	for (const row of rows) for (const axis of ["x", "y", "z"]) target[axis] += row[axis] / rows.length;
	return { target, radius: Math.max(1, ...rows.map(row => Math.hypot(row.x - target.x, row.y - target.y, row.z - target.z) + row.radius)) };
};
/** The ball around the scene's things ({x, y, z, radius} each), or null. While the eye cannot stand far enough away to
 * see it whole (`fits(radius)`), the widest thing is left out: a lawn or a sky must not push the eye past its own sight. */
export function boundOfScene(rows, fits) {
	if (!rows.length) return null;
	const things = rows.toSorted((a, b) => a.radius - b.radius);
	while (things.length > 1 && !fits(spread(things).radius)) things.pop();
	return spread(things);
}

export function presetFraming(key, target, filmback) {
	if (CAMERA_PRESETS[key]) {
		const framed = cameraPresetFraming(key, target, filmback);
		return framed && { pos: framed.pos, yaw: framed.yaw, pitch: framed.pitch, fovDeg: framed.fovDeg, cameraPresetId: key, presetKey: null };
	}
	const p = PRESETS[key];
	if (!p) return null;
	const az = (p.azimuth * Math.PI) / 180, el = (p.elevation * Math.PI) / 180;
	// A thing wider than the preset's distance is seen from outside it.
	const distance = target.fromObject ? Math.max(p.distance, target.height * 0.8 + 0.5) : p.distance;
	const horizontal = distance * Math.cos(el), targetY = target.fromObject ? target.y : p.targetY;
	const pos = {
		x: target.x + horizontal * Math.sin(az),
		y: target.fromObject ? Math.max(targetY + distance * Math.sin(el), 0.15) : p.height ?? Math.max(targetY + distance * Math.sin(el), 0.15),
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
