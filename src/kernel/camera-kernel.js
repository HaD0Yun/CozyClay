// The page's camera, travel and placement modules answered by the kernel (lane tr-camera): `view.camera` of the
// viewport module (cc-view camera/tr_camera.rs, chained from page/slots/camera_modules.rs), one synchronous JSON call
// per function, through bind/camera.js's session. Each export keeps the name and arguments of the JS module it
// replaced (fly-speed.js, dolly-spring.js, controls.jsx, editor-view-frame.js, plan-navigation.js, route-owner.js,
// root-path.js, object-travel.js, cuts.js, camera-move.js, closeup-framing.js). What the kernel answers as "the same"
// (null) is handed back as the caller's own object, so identity checks read as they did.
import { cameraCall, shotIndexAtFrame } from "./bind/camera.js";
import { standingHeight } from "../lowvis/studio/figure.js";

export {
	shotIndexAtFrame, shotAtFrame, cutAtFrame, addShotAtFrame, appendShotGrowingTake, resizeShot, removeShot, renameShot,
	reorderShot, duplicateShot, moveCameraKey, removeCameraKey,
} from "./bind/camera.js";

const call = (op, ...args) => cameraCall(op, ...args);
const list = objects => (objects instanceof Map ? [...objects.values()] : Array.isArray(objects) ? objects : []);

// fly-speed.js
/** A typed or computed speed inside the range; NaN for a value that is not a number (`Number(value)`, the page's). */
export function clampFlySpeed(value) {
	const number = Number(value);
	return Number.isFinite(number) ? call("clampFlySpeed", number) : Number.NaN;
}
export const stepFlySpeed = (speed, deltaY) => call("stepFlySpeed", speed, deltaY);

// dolly-spring.js
export const substeppedSpringStep = (pos, vel, target, omega, dt) => call("substeppedSpringStep", pos, vel, target, omega, dt);
export const pullReach = (scheduleSpeed, omega, seconds) => call("pullReach", scheduleSpeed, omega, seconds);
export const joinedStep = (s, ahead, asked, end, omega, dt) => call("joinedStep", s, ahead, asked, end, omega, dt);

// controls.jsx (FlyControls is the kernel view's own: cc-view camera/controls.rs)
const point = p => p && { x: p.x, y: p.y, z: p.z };
/** The unit forward vector `{ x, y, z }` of a YXZ camera at yaw and pitch. */
export const forwardFrom = (yaw, pitch) => call("forwardFrom", yaw, pitch);
/** `{ yaw, pitch }` that point a camera at `target` from `position`. */
export const aimAt = (position, target) => call("aimAt", point(position), point(target));

// editor-view-frame.js: the kernel answers the angles; the caller's camera takes them (FlyControls rewrote its rotation
// from the look angles every frame, so both are set)
export function frameEditorView(camera, look, position, target) {
	if (!camera) return false;
	const framed = call("frameEditorView", point(position), point(target));
	look.yaw = framed.yaw;
	look.pitch = framed.pitch;
	camera.position.set(framed.position.x, framed.position.y, framed.position.z);
	camera.rotation.order = "YXZ";
	camera.rotation.set(...framed.rotation);
	camera.updateProjectionMatrix();
	return true;
}

// plan-navigation.js
export const PLAN_EXTENT = 12.4;
export const planZoomLabel = zoom => call("planZoomLabel", zoom);
/** The floor box the board's content covers (`{ points, boxes }`), or null when there is none. */
export const planContentBounds = ({ points = [], boxes = [] }) => call("planContentBounds", { points, boxes });
/** The framing the plan opens with over content `bounds` (planContentBounds) at `zoom`. */
export const openingPlanView = (bounds, aspect, zoom) => call("openingPlanView", bounds, aspect, zoom);
/** Pan by a pointer movement in CSS pixels: the floor under the pointer follows it. */
export const pannedPlanView = (view, dx, dy, paneHeight) => call("pannedPlanView", view, dx, dy, paneHeight);
/** Zoom by a factor about a pane point (u, v in -1..1, v down), keeping the floor point there. */
export const zoomedPlanView = (view, factor, u, v, aspect) => call("zoomedPlanView", view, factor, u, v, aspect);
/** Set the orthographic plan camera to a view, for a pane of this aspect. */
export function applyPlanView(camera, view, aspect) {
	const f = call("applyPlanView", { x: view.x, z: view.z, zoom: view.zoom }, aspect);
	camera.top = f.top;
	camera.bottom = f.bottom;
	camera.left = f.left;
	camera.right = f.right;
	camera.position.x = f.x;
	camera.position.z = f.z;
	camera.updateProjectionMatrix();
	camera.updateMatrixWorld();
}

// route-owner.js
/** The record whose route a selection stands for (the caller's own object), or null. */
export function routeOwnerFor(objects, selectedId) {
	if (!selectedId) return null;
	const records = list(objects), index = call("routeOwnerFor", records, selectedId);
	return index === null ? null : records[index];
}

// root-path.js. What the kernel reads of a character goes (never its takes); its pose is the caller's own.
export const PIN_TRANSITION_SECONDS = 0.5;
const placed = character => character && { x: character.x, y: character.y, z: character.z, rot: character.rot, posture: character.posture, model: character.model, scale: character.scale,
	layer: character.layer?.waypoints ? { waypoints: character.layer.waypoints } : undefined, placementKeys: character.placementKeys };
const withPose = (placement, character) => {
	if (placement && Object.hasOwn(placement, "pose")) placement.pose = character.pose;
	return placement;
};
export const sampleRootPath = (character, frame) => call("sampleRootPath", placed(character), frame);
export const resolveCharacterPlacement = (character, frame, { takeRoot = null } = {}) => withPose(call("resolveCharacterPlacement", placed(character), frame, takeRoot), character);
/** Where a character stands at `frame`: the character itself when nothing moves it. */
export function placementAt(character, frame, { takeRoot = null } = {}) {
	const answer = call("placementAt", placed(character), frame, takeRoot);
	if (answer === null) return character;
	if (answer.$merge) return { ...character, ...answer.$merge };
	return withPose(answer, character);
}

// object-travel.js. A take's object tracks (a Map of typed arrays) go to the kernel once and are named by a key after.
const trackKeys = new WeakMap();
let trackCount = 0;
const arrayOf = value => (value && typeof value.length === "number" ? Array.from(value) : undefined);
function keepTracks(tracks, key) {
	const plain = {};
	for (const [id, track] of tracks) {
		if (!track) continue;
		plain[id] = { frameCount: track.frameCount, pos: arrayOf(track.pos), quat: arrayOf(track.quat), vis: arrayOf(track.vis), lvl: arrayOf(track.lvl), hold: arrayOf(track.hold), world: arrayOf(track.world) };
	}
	call("keepTracks", key, plain);
}
/** The take as the kernel reads it: `{ frameCount, fps, tracks: key }`. */
function takeArg(take) {
	if (!take || typeof take !== "object") return {};
	const out = { frameCount: take.frameCount, fps: take.fps }, tracks = take.objectTracks;
	if (tracks && typeof tracks.get === "function" && typeof tracks[Symbol.iterator] === "function") {
		let key = trackKeys.get(tracks);
		if (!key) {
			key = `tracks-${++trackCount}`;
			trackKeys.set(tracks, key);
			keepTracks(tracks, key);
		}
		out.tracks = key;
	}
	return out;
}
/** One travel op; a key the kernel let go of is kept again and the op asked once more. */
function travel(op, take, makeArgs) {
	const given = takeArg(take);
	try {
		return call(op, ...makeArgs(given));
	} catch (error) {
		if (!given.tracks || !String(error?.message).startsWith("$tracks ")) throw error;
		keepTracks(take.objectTracks, given.tracks);
		return call(op, ...makeArgs(given));
	}
}
const matrixInto = (elements, out) => (elements === null ? null : out && typeof out.fromArray === "function" ? out.fromArray(elements) : { elements });

export const travelPose = (object, at) => call("travelPose", object, at);
export const trackShown = (id, frame, take, objects = null) => travel("trackShown", take, t => [id, frame, t, objects ? list(objects) : null]);
export const trackLevel = (id, frame, take) => travel("trackLevel", take, t => [id, frame, t]);
/** The world matrix a record is drawn with at `frame` (into `out`, a Matrix4, when given), or null when nothing travels. */
export const sceneObjectTravelMatrixAt = (objects, id, frame, take = {}, out = null) => matrixInto(travel("sceneObjectTravelMatrixAt", take, t => [list(objects), id, frame, t]), out);
/** The rigid motion a record's travel hands to what rides it (into `out` when given), or null. */
export const sceneObjectCarryMatrixAt = (objects, id, frame, take = {}, out = null) => matrixInto(travel("sceneObjectCarryMatrixAt", take, t => [list(objects), id, frame, t]), out);
/** Where a point riding `objectId` stands at `frame`; the point itself when nothing carries it. */
export function carriedPointAt(objects, objectId, point, frame, take = {}) {
	if (!point || !objectId) return point;
	return travel("carriedPointAt", take, t => [list(objects), objectId, point, frame, t]) ?? point;
}
/** The records as they stand at `frame`: the list itself when nothing moves, each untouched record as it is. */
export function sceneObjectsAt(objects, frame, take = {}) {
	const placed = travel("sceneObjectsAt", take, t => [objects, frame, t]);
	return placed === null ? objects : placed.map((record, index) => record ?? objects[index]);
}

// camera-move.js
export const CAMERA_PRESETS = Object.freeze(Object.fromEntries(Object.entries(call("cameraPresets")).map(([id, preset]) => [id, Object.freeze(preset)])));
export const EASES = Object.freeze(Object.assign(Object.create(null), Object.fromEntries(call("easeNames").map(name => [name, t => call("ease", name, t)]))));
export const cameraPresetFraming = (id, subject = {}, filmback = {}) => call("cameraPresetFraming", id, subject, filmback);
export const captureFraming = state => call("captureFraming", state);
export const classifyMove = (a, b, subject, opts) => call("classifyMove", a, b, subject, opts);
export const moveSlate = move => call("moveSlate", move);
/** The framing of keyed move `keys` at `frame`; `subject` a ground point, or where it stands at a frame (a function). */
export function cameraMoveAt(keys, subject, frame, filmback = {}) {
	if (typeof subject !== "function") return call("cameraMoveAt", keys, subject, frame, filmback);
	return call("cameraMoveAtKeyed", keys, keys.map(key => subject(key.frame)), frame, filmback);
}
export const moveSequenceSlate = segments => call("moveSequenceSlate", segments);
export const moveSequencePhrase = segments => call("moveSequencePhrase", segments);
export const shortestArc = (a, b) => call("shortestArc", a, b);
export const easeInOut = EASES.easeInOut;
const easeNames = new Map(Object.entries(EASES).map(([name, ease]) => [ease, name]));
/**
 * The framing `t` of the way from `a` to `b` about `anchor` (`{ x, z }` or `{ from, to }`). `ease` is one of EASES (a
 * function goes to the kernel by its name; any other is refused).
 */
export function interpolateFraming(a, b, anchor, t, ease = easeInOut, filmback = {}) {
	const name = easeNames.get(ease);
	if (!name) throw new Error("interpolateFraming: ease must be one of EASES");
	return call("interpolateFraming", a, b, anchor, t, name, filmback);
}

// cuts.js (the editors are bind/camera.js's, re-exported above)
export const createShot = (...args) => call("createShot", ...args);
export const initialShots = () => call("initialShots");
export const cameraAtFrame = (shots, anchor, frame, filmback = {}) => call("cameraAtFrame", shots, anchor, frame, filmback);

// camera-direction.js: the follow and rail cameras of every shot, built by the kernel (cc-view camera_direction.rs).
// The callbacks go as their answers: `yawDegOf` per shot, `aimAt` for the cast a rail aims at over its shot, `bodyAt`
// over the frames of every shot that follows or rails. `reuse` (a Map the caller keeps while every input but the shots
// stays the same) keeps those answers, so a camera edit asks the cast nothing again.
const REUSED = Symbol("camera-kernel answers");
export function buildShotCameraTracks({ shots, subjectTrack, fps, yawDeg = 0, yawDegOf = () => yawDeg, aimAt = () => null, filmback = {}, bodyAt = () => null, fovDeg = 45, reuse = null }) {
	const kept = reuse ? reuse.get(REUSED) ?? reuse.set(REUSED, { yaws: new Map(), aims: new Map(), bodies: new Map() }).get(REUSED) : null;
	const ask = (table, key, answer) => {
		if (!kept) return answer();
		if (!kept[table].has(key)) kept[table].set(key, answer());
		return kept[table].get(key);
	};
	const yaws = [], aims = {}, bodies = {}, last = subjectTrack.length - 1;
	for (const shot of shots) {
		const camera = call("createCameraBlock", shot.camera ?? null);
		if (camera.mode === "keys") {
			yaws.push(0);
			continue;
		}
		yaws.push(ask("yaws", `${shot.id}|${shot.startFrame}|${JSON.stringify(shot.subjectIds ?? null)}`, () => yawDegOf(shot)));
		const ids = camera.aim && !camera.aim.point ? camera.aim.ids ?? [] : [];
		for (let frame = shot.startFrame; frame <= Math.min(last, shot.endFrame); frame++) {
			if (!(frame in bodies)) bodies[frame] = ask("bodies", frame, () => bodyAt(frame) ?? null);
			for (const id of ids) aims[`${id}|${frame}`] ??= ask("aims", `${id}|${frame}`, () => aimAt(id, frame) ?? null);
		}
	}
	return call("buildShotCameraTracks", { shots, subjectTrack, fps, filmback, fovDeg, yaws, aims, bodies });
}
/** The frames of the keys a camera halts at for no reason. */
export const cameraKeyStops = (keys = []) => call("cameraKeyStops", keys);
/** A receipt warning for a shot whose camera keys halt a move (none when they do not). */
export const cameraKeyWarnings = shot => call("cameraKeyWarnings", shot);

// closeup-framing.js; a refusal comes back as an Error with the code and words of the StudioProtocolError the JS threw
// (`refusal`; the caller throws it as one)
export const CLOSEUP_PANE = Object.freeze({ width: 420, height: 480 });
function protocol(op, ...args) {
	try {
		return call(op, ...args);
	} catch (error) {
		const refused = /^\$([A-Z_]+) ([\s\S]*)$/.exec(String(error?.message ?? ""));
		if (refused) throw Object.assign(new Error(refused[2]), { refusal: refused[1] });
		throw error;
	}
}
export const closeupTargets = (args, { objects, characters = [] }, receipt = null) =>
	protocol("closeupTargets", args, { objects: objects.map(({ id, parent }) => ({ id, parent })), characters: characters.map(({ id }) => ({ id })) }, receipt);
export const figureSpot = (box, view = "three-quarter") => call("figureSpot", box, view);
export const closeupCameras = (box, { aspect = CLOSEUP_PANE.width / CLOSEUP_PANE.height, figureHeight = standingHeight() } = {}) => call("closeupCameras", box, { aspect, figureHeight });
