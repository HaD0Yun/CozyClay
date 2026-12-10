// The rail schedule, rail head, screen box and made-card pose math, answered by the kernel: the viewport module's
// `railSchedule.*`, `railHead.*`, `holdBody.screenBox` and `madePose.*` methods (crate cc-viewport, page_camera.rs,
// over cc-view's ports of camera-rail-schedule.js, camera-rail-head.js and camera-hold-body.js and cc-pose's port of
// made-pose.js), one synchronous JSON call each. Each export keeps the name, arguments and answer of the JS function
// it replaced. The module is loaded when this file is first imported (the same instance the viewport uses; Node
// reads it from disk).
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's camera math did not load: ${error?.message ?? error}`;
}

function math(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's camera math did not load");
	return kernel.view(method, params);
}

// camera-rail-schedule.js: the names of the answers the callers test

export const RAIL_SCHEDULE_TOO_SHORT = "too-short";
export const RAIL_OWNER_RAIL = "rail";
export const RAIL_OWNER_KEYS = "keys";

/** The persisted rail is usable when it holds at least two finite points. */
export const isRailUsable = (cameraRail) => math("railSchedule.usable", { cameraRail: cameraRail ?? null });
/** What the Rail Follow clip looks like now: { kind, startFrame?, endFrame? }. */
export const resolveRailSchedule = ({ railFollow, cameraRail, frameCount } = {}) =>
	math("railSchedule.resolve", { railFollow: railFollow ?? null, cameraRail: cameraRail ?? null, frameCount });
/** Is `frame` inside the clip? Both ends are inclusive. */
export const activeAt = (schedule, frame) => math("railSchedule.activeAt", { schedule: schedule ?? null, frame });
/** Which camera owns `frame`: "none", "rail" or "keys". */
export const railCameraOwner = ({ followEnabled, railUsable, schedule, frame } = {}) =>
	math("railSchedule.owner", { followEnabled: followEnabled ?? null, railUsable: railUsable ?? null, schedule: schedule ?? null, frame });
/** The default clip range for a freshly drawn rail: the whole timeline, or null. */
export const defaultRailRange = (frameCount) => math("railSchedule.defaultRange", { frameCount });
/** An authored range fitted into the timeline (never grown), or null. */
export const clampRailRange = (range, frameCount) => math("railSchedule.clampRange", { range: range ?? null, frameCount });
/** A redrawn geometry keeps an authored time range, but never stale OFF. */
export const railFollowForNewGeometry = (existing, frameCount) => math("railSchedule.forNewGeometry", { existing: existing ?? null, frameCount });

// camera-rail-head.js

/** A stored head, normalized: angles to 0.1 degree, null when it is the default (follow, no hand angle). */
export const cloneRailHead = (value) => math("railHead.clone", { value: value ?? null });
/** A crane mark's turn, normalized like the head: { yawDeg?, pitchDeg? }, a zero left out. */
export const craneMarkTurn = (point) => math("railHead.craneMarkTurn", { point: point ?? null });
/** The turn the crane marks give at arc progress 0..1 ({ yawDeg, pitchDeg }); null when no mark turns. */
export const railTurnAt = (crane, progress) => math("railHead.turnAt", { crane: crane ?? null, progress });
/** How a hand change of the camera on a rail frame reads: { hold, head? }, or null for a move. */
export const railHandTurn = (shown, position, look, left) => math("railHead.handTurn", { shown, position, look, left: left ?? null });
/** The tilt a rail's controls show (degrees). */
export const railShownPitchDeg = (camera, followPitchDeg = 0) =>
	math("railHead.shownPitchDeg", { camera: { head: camera?.head ?? null, aim: camera?.aim ?? null }, followPitchDeg });
/** Follow on keeps the subject centred (null); follow off holds the angle shown now. */
export const toggleRailHeadFollow = (head, shown) => math("railHead.toggleFollow", { head: head ?? null, shown });

// camera-hold-body.js

/** Where joints land in the picture of { pos, yaw, pitch }: their NDC box, or null when one is behind the lens. */
export const screenBox = (sample, points, { tanV, aspect }) =>
	math("holdBody.screenBox", { sample: { pos: sample.pos, yaw: sample.yaw, pitch: sample.pitch }, points, tanV, aspect });

// made-pose.js: the kernel answers each record's pose, laid over the record as the JS's spread did

const poseOf = ({ x, y, z, rotX, rot, rotZ }) => ({ x, y, z, rotX, rot, rotZ });

/** The records (the root first) in the root's frame: the root on x = z = 0 facing yaw 0, its height and tilt kept. */
export function toRootFrame(records) {
	const poses = math("madePose.toRootFrame", { records: records.map(poseOf) });
	return records.map((record, index) => ({ ...record, ...poses[index] }));
}
/** Root-frame records put at { x, y?, z, rot }: the root's floor point and yaw; y, when given, is the root's height. */
export function fromRootFrame(records, position = {}) {
	const poses = math("madePose.fromRootFrame", { records: records.map(poseOf), position });
	return records.map((record, index) => ({ ...record, ...poses[index] }));
}
