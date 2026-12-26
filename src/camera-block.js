import { createTiming, timingIsFlat } from "./speed-envelope.js";
import { cloneRailHead, craneMarkTurn } from "./camera-rail-head.js";

// Pure Camera Block model. A shot owns one complete camera instruction, like
// the camera card clipped to a single strip of film.

const CAMERA_MODES = Object.freeze(["keys", "follow", "rail"]);
// Blocks returned by this module are already normalized. Marking them lets
// updateCameraBlock skip a redundant normalization pass while its final
// create still clones every nested value for immutable caller ownership.
const CANONICAL_CAMERA_BLOCKS = new WeakSet();

const CAMERA_FOLLOW_DEFAULTS = Object.freeze({
	distance: 3,
	height: 1.6,
	response: 0.7,
	lead: 0.25,
	railStartMode: "head",
	pitchOffsetDeg: 0,
	orbitOffsetDeg: 0,
});

function cloneRail(points) {
	return Array.isArray(points) ? points.map((point) => ({ x: point.x, z: point.z })) : null;
}

/** Per-frame aim local to the shot; position, lens and roll stay on the rail. */
function cloneAimTake(value) {
	if (!value || !Number.isInteger(value.startFrame) || value.startFrame < 0
		|| !Array.isArray(value.samples) || !value.samples.length
		|| value.startFrame + value.samples.length > 28800
		|| !value.samples.every(sample => sample && Number.isFinite(sample.yaw) && Number.isFinite(sample.pitch))) return null;
	return { startFrame: value.startFrame, samples: value.samples.map(({ yaw, pitch }) => ({ yaw, pitch })) };
}

/**
 * The crane axis a rail may carry: height marks along the dolly's arc
 * progress ({ points: [{ t, height }] }, endpoints pinned at t 0 and 1, at
 * most 8 marks). A legacy { start, end } pair reads as its two endpoints.
 * Null = flat rail at the follow height (every pre-crane document). Marks
 * clamp to a 0.1 m floor — a lens below the deck is never authorable.
 * A mark may also turn the head there (yawDeg / pitchDeg, camera-rail-head.js
 * railTurnAt); a mark without a turn stores none.
 */
function cloneCraneHeight(value) {
	if (!value || typeof value !== "object") return null;
	const raw = Array.isArray(value.points)
		? value.points
		: Number.isFinite(value.start) && Number.isFinite(value.end)
			? [{ t: 0, height: value.start }, { t: 1, height: value.end }]
			: null;
	if (!raw) return null;
	const cleaned = raw
		.filter((point) => point && Number.isFinite(point.t) && Number.isFinite(point.height))
		.map((point) => ({ t: Math.max(0, Math.min(1, point.t)), height: Math.max(0.1, point.height), ...craneMarkTurn(point) }))
		.sort((a, b) => a.t - b.t)
		// duplicate marks: the later-authored one wins
		.filter((point, i, arr) => i === arr.length - 1 || arr[i + 1].t - point.t > 1e-6)
		.slice(0, 8);
	if (cleaned.length < 2) return null;
	cleaned[0] = { ...cleaned[0], t: 0 };
	cleaned[cleaned.length - 1] = { ...cleaned[cleaned.length - 1], t: 1 };
	return { points: cleaned };
}

function cloneRailFollow(value) {
	if (!value || typeof value !== "object") return null;
	if (value.mode === "off") return { mode: "off" };
	if (value.mode === "range") return {
		mode: "range",
		startFrame: value.startFrame,
		endFrame: value.endFrame,
	};
	return null;
}

/**
 * What a rail shot's head holds: up to 4 cast ids (their middle, frame by
 * frame, at their chest or at a world height) or one world point. Null = the follow subject (every older shot).
 * Like the crane, an aim and a lens of its own (focalMm) ride the rail and
 * are left out of the block without one, so untouched shots stay byte-stable.
 * `picked` marks a cast the user chose by hand: when one of them is gone the camera holds still, where
 * any other cast aim turns to the follow subject (camera-direction.js).
 */
function cloneRailAim(value) {
	const ids = Array.isArray(value?.ids) ? value.ids.filter((id) => typeof id === "string" && id).slice(0, 4) : [];
	if (ids.length) return { ids, ...(Number.isFinite(value.height) ? { height: value.height } : {}), ...(value.picked === true ? { picked: true } : {}) };
	const point = value?.point;
	return point && [point.x, point.y, point.z].every(Number.isFinite) ? { point: { x: point.x, y: point.y, z: point.z } } : null;
}

/**
 * A camera roll in degrees about the lens axis. Positive turns the camera's
 * top toward screen left (the sign of three.js rotation.z, like yaw's positive
 * left turn), so the picture tilts clockwise. Wrapped into -180..180; the seam
 * keeps the input's side (180 from above, -180 otherwise). Anything that is
 * not a finite number is 0 (level).
 */
export function cameraRoll(value) {
	if (typeof value !== "number" || !Number.isFinite(value)) return 0;
	const wrapped = ((((value + 180) % 360) + 360) % 360) - 180;
	if (wrapped === -180) return value > 0 ? 180 : -180;
	return wrapped + 0;
}

/** The aim, head, lens and roll fields a block with a rail carries (none without one). */
export function railShotFields(value, cameraRail, follows = value.mode === "follow") {
	const aim = cameraRail ? cloneRailAim(value.aim) : null;
	const head = cameraRail ? cloneRailHead(value.head) : null;
	const focalMm = (cameraRail || follows) && Number.isFinite(value.focalMm) && value.focalMm > 0 ? value.focalMm : null;
	const rollDeg = cameraRail ? cameraRoll(value.rollDeg) : 0;
	const aimTake = cameraRail ? cloneAimTake(value.aimTake) : null;
	return { ...(cameraRail && value.keyedRail === true ? { keyedRail: true } : {}),
		...(aim ? { aim } : {}), ...(head ? { head } : {}), ...(focalMm ? { focalMm } : {}), ...(rollDeg ? { rollDeg } : {}), ...(aimTake ? { aimTake } : {}) };
}

/** Build a complete block from a partial or stored camera value. */
export function createCameraBlock(input = {}) {
	const value = input && typeof input === "object" ? input : {};
	const mode = CAMERA_MODES.includes(value.mode) ? value.mode : "keys";
	const followCam = { ...CAMERA_FOLLOW_DEFAULTS, ...(value.followCam ?? {}) };
	const cameraRail = cloneRail(value.cameraRail);
	// The crane is always on for a rail: a stored null (older projects, an
	// explicit "off" patch) normalizes to the flat two-mark profile at the
	// follow height, which is exactly what "no crane" rendered as.
	const craneHeight = cloneCraneHeight(value.craneHeight)
		?? (mode === "rail" && cameraRail
			? { points: [{ t: 0, height: followCam.height }, { t: 1, height: followCam.height }] }
			: null);
	// The dolly's speed curve along the rail — same grammar as a prop path's
	// timing. Flat heals to null so untouched shots stay byte-stable.
	const dollyTiming = createTiming(value.dollyTiming);
	const block = {
		mode,
		followCam,
		cameraRail,
		railFollow: cloneRailFollow(value.railFollow),
		craneHeight,
		dollyTiming: timingIsFlat(dollyTiming) ? null : dollyTiming,
		...railShotFields(value, cameraRail),
	};
	CANONICAL_CAMERA_BLOCKS.add(block);
	return block;
}

/** Camera Blocks must never share nested settings across shots. */
export function cloneCameraBlock(camera) {
	return createCameraBlock(camera);
}

/** Immutable nested update used by both the sidebar and timeline inspector. */
export function updateCameraBlock(camera, patch = {}) {
	const current = camera && typeof camera === "object" && CANONICAL_CAMERA_BLOCKS.has(camera)
		? camera
		: createCameraBlock(camera);
	const change = patch && typeof patch === "object" ? patch : {};
	return createCameraBlock({
		...current,
		...change,
		followCam: change.followCam
			? { ...current.followCam, ...change.followCam }
			: current.followCam,
		cameraRail: Object.hasOwn(change, "cameraRail") ? change.cameraRail : current.cameraRail,
		railFollow: Object.hasOwn(change, "railFollow") ? change.railFollow : current.railFollow,
		craneHeight: Object.hasOwn(change, "craneHeight") ? change.craneHeight : current.craneHeight,
		dollyTiming: Object.hasOwn(change, "dollyTiming") ? change.dollyTiming : current.dollyTiming,
	});
}

/** Removing an imported rail returns to its original camera keys. */
export function removeCameraRail(camera) {
	const current = camera && typeof camera === "object" && CANONICAL_CAMERA_BLOCKS.has(camera)
		? camera
		: createCameraBlock(camera);
	return updateCameraBlock(current, {
		mode: current.mode === "rail" ? current.keyedRail ? "keys" : "follow" : current.mode,
		cameraRail: null,
		railFollow: current.keyedRail ? { mode: "off" } : null,
		craneHeight: null,
		...(current.keyedRail ? { dollyTiming: null } : {}),
	});
}
