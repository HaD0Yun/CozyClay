// Bind slot "camera" (index.js, native/kernel/PORT-BIND.md). Owner: lane bind-camera.
// The camera modules the panels and the shot commands call, answered by the kernel: `view.camera` of the viewport
// module (cc-view page/slots/camera_modules.rs), one synchronous JSON call each. The viewport module is loaded when
// this file is first imported (the same instance view-shadow.js draws with) and keeps one session of its own for these
// calls, so they answer with or without the kernel viewport on the pane.
//
// What comes back is the JS module's answer as JSON: a value the edit left as it was is handed back as the same
// object (shared), so a caller's `next !== before` and `before.includes(shot)` read as they did with the JS modules.
// The ids an editor makes are made here by stable-items.js and handed to the kernel with the call, so every id of
// the page still comes from one counter (an id the kernel makes and one the page makes never meet).
import { loadViewWasm } from "../view-wasm.js";
import { createStableItemId } from "../../stable-items.js";

const SESSION = "camera-modules";
// A camera the viewport session is opened with; these calls never read it.
const EYE = { type: "PerspectiveCamera", position: [0, 1.6, 5], quaternion: [0, 0, 0, 1], up: [0, 1, 0], near: 0.1, far: 1000, zoom: 1, fov: 45, aspect: 16 / 9 };

let kernel = null;
let reason = null;
let calls = 0;

/** Use `module` ({ view(method, params) }) for the camera calls: opens this slot's session and checks that it answers. */
export function installCameraKernel(module) {
	module.view("view.open", { view: SESSION, setup: {}, state: { cameras: { editor: EYE } } });
	module.view("view.camera", { view: SESSION, op: "initialShots", args: [] });
	kernel = module;
	reason = null;
	return module;
}

try {
	installCameraKernel(await loadViewWasm());
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's camera modules did not load: ${error?.message ?? error}`;
}

/** Whether the camera calls are answered by the kernel (and how many were), and why not. */
export function cameraKernelState() {
	return { kernel: Boolean(kernel), reason, calls };
}

/** Untouched parts of `next` handed back as the objects of `prev` (array items matched by id, else by place). */
export function share(prev, next) {
	if (prev === next) return prev;
	if (Array.isArray(next)) {
		if (!Array.isArray(prev)) return next;
		const byId = new Map(prev.filter(item => item && typeof item === "object" && item.id !== undefined).map(item => [item.id, item]));
		const out = next.map((item, index) => share(item && typeof item === "object" && byId.has(item.id) ? byId.get(item.id) : prev[index], item));
		return out.length === prev.length && out.every((item, index) => item === prev[index]) ? prev : out;
	}
	if (next && typeof next === "object") {
		if (!prev || typeof prev !== "object" || Array.isArray(prev)) return next;
		const keys = Object.keys(next);
		let same = keys.length === Object.keys(prev).length;
		const out = {};
		for (const key of keys) {
			out[key] = share(prev[key], next[key]);
			if (out[key] !== prev[key] || !Object.hasOwn(prev, key)) same = false;
		}
		return same ? prev : out;
	}
	return next;
}

/** The ids `op` may make over `args` (cuts.js: one shot and its camera keys), or undefined when it makes none. */
function idsFor(op, args) {
	if (op === "duplicateShot") {
		const source = Array.isArray(args[0]) ? args[0].find(shot => shot?.id === args[1]) : null;
		const keys = Array.isArray(source?.cameraKeys) ? source.cameraKeys.length : 0;
		return { shot: [createStableItemId("shot")], "camera-key": Array.from({ length: keys }, () => createStableItemId("camera-key")) };
	}
	if (op === "cutAtFrame" || op === "addShotAtFrame" || op === "appendShotGrowingTake" || op === "createShot") {
		return { shot: [createStableItemId("shot")], "camera-key": [createStableItemId("camera-key")] };
	}
	return undefined;
}

/** One camera-module call by its JS name; a JS throw comes back as an Error with the JS's words. */
export function cameraCall(op, ...args) {
	if (!kernel) throw new Error(reason ?? "the kernel's camera modules are not loaded");
	while (args.length && args[args.length - 1] === undefined) args.pop();
	calls++;
	return kernel.view("view.camera", { view: SESSION, op, args, ids: idsFor(op, args), stamp: Date.now().toString(36) }).value;
}

/** The call `op` answered by the kernel; `keep` shares the answer with an argument. */
function bound(op, keep = (args, out) => share(args[0], out)) {
	return (...args) => {
		if (!kernel) throw new Error(reason ?? "the kernel's camera modules are not loaded");
		return keep(args, cameraCall(op, ...args));
	};
}
const plain = (args, out) => out;

// cuts.js
export const shotIndexAtFrame = bound("shotIndexAtFrame", plain);
/** cuts.js `shotAtFrame`: the shot at the kernel's index, the caller's own object. */
export function shotAtFrame(shots, frame) {
	const index = shotIndexAtFrame(shots, frame);
	return index < 0 ? null : shots[index];
}
export const cutAtFrame = bound("cutAtFrame");
export const addShotAtFrame = bound("addShotAtFrame");
export const appendShotGrowingTake = bound("appendShotGrowingTake", (args, out) => (out ? { ...out, shots: share(args[0], out.shots) } : out));
export const resizeShot = bound("resizeShot");
export const removeShot = bound("removeShot");
export const renameShot = bound("renameShot");
export const reorderShot = bound("reorderShot");
export const duplicateShot = bound("duplicateShot");
export const moveCameraKey = bound("moveCameraKey");
export const removeCameraKey = bound("removeCameraKey");
// shot-lens.js
export const shotWithLens = bound("shotWithLens");

// camera-travel.js, camera-performance.js and the rail take of use-rail-recording.jsx (lane page-camera:
// cc-view camera/page_ops.rs). The JS's callbacks go as data: a compile `out` as its joints and boxes per frame,
// `opts.aimAt` as a table, and a body's own solid (solid-kernel.js) answered here when the kernel asks for a sight line
// through its box (`$needs`), then the call is made again with those answers.

/** A compile's out as the kernel reads it: `{ f0, frames: [P...], boxes: [{ id: box }...] }` (box: pos, R, half, ignore, carried). */
function compileOf(out) {
	const f0 = out?.f0 ?? 0, frames = (out?.frames ?? []).map(frame => frame?.s?.P ?? []);
	const boxes = frames.map((_, k) => {
		const at = out?.ctx?.objectsAt?.(f0 + k) ?? {};
		return Object.fromEntries(Object.entries(at).map(([id, box]) => [id, box && { pos: box.pos, R: box.R, half: box.half, ...(box.ignore ? { ignore: true } : {}), ...(box.carried ? { carried: true } : {}) }]));
	});
	return { f0, frames, boxes };
}

/** `op` over a compile with solids: the kernel's `$needs` answered by `solids[id].hits(box, eye, p)` until it has them all. */
function withSolids(op, out, solids, makeArgs) {
	const ids = Object.keys(solids ?? {}), hits = [];
	for (let round = 0; round < 64; round++) {
		const answer = cameraCall(op, ...makeArgs({ ids, hits }));
		if (!answer || !Array.isArray(answer.$needs)) return answer;
		for (const [id, frame, eye, p] of answer.$needs) hits.push([id, frame, eye, p, Boolean(solids[id].hits(out?.ctx?.objectsAt?.(frame)?.[id], eye, p))]);
	}
	throw new Error(`${op}: the kernel kept asking for sight lines through solids`);
}

/** camera-travel.js `travelSpan(out, frames)`. */
export const travelSpan = (out, frames) => cameraCall("travelSpan", compileOf(out), frames);

/** camera-travel.js `planTravel(out, frames, opts)`. */
export function planTravel(out, frames, opts) {
	const { aimAt, solids, ...rest } = opts ?? {};
	const compile = compileOf(out), aims = aimAt ? Object.fromEntries(frames.map(frame => [frame, aimAt(frame) ?? null])) : undefined;
	return withSolids("planTravel", out, solids, given => [compile, frames, { ...rest, ...(aims ? { aims } : {}), solids: given }]);
}

/** camera-travel.js `travelTrack({ shot, frameCount, fps, aimAt, filmback, fovDeg })`: aimAt asked for the shot's first subject and its rail's cast on every frame of the timeline and the shot. */
export function travelTrack({ shot, frameCount, fps, aimAt, filmback, fovDeg }) {
	const ids = [...new Set([shot?.subjectIds?.[0], ...(shot?.camera?.aim?.ids ?? [])].map(id => `${id}`))], table = {};
	const last = Math.max(frameCount, (shot?.endFrame ?? 0) + 1);
	for (const id of ids) for (let f = 0; f < last; f++) table[`${id}|${f}`] = aimAt(id === "undefined" ? undefined : id, f) ?? null;
	return cameraCall("travelTrack", { shot, frameCount, fps, aimAt: table, filmback, fovDeg });
}

/** camera-travel.js `travelChecks(out, cams, { aspect, solids })`. */
export function travelChecks(out, cams, { aspect, solids } = {}) {
	const compile = compileOf(out);
	return withSolids("travelChecks", out, solids, given => [compile, cams, { aspect, solids: given }]);
}

// camera-performance.js
export const framingFromCamera = (camera, look) => cameraCall("framingFromCamera", camera && { position: camera.position && { x: camera.position.x, y: camera.position.y, z: camera.position.z }, fov: camera.fov }, look && { yaw: look.yaw, pitch: look.pitch });
export const cameraPerformanceKeys = (samples, range) => cameraCall("cameraPerformanceKeys", samples, range);
let performances = 0;
/** camera-performance.js `createCameraPerformance`: the samples kept by the kernel, the animation frame and the clock the page's. */
export function createCameraPerformance({ now = () => performance.now() / 1000, sample, onFrame } = {}) {
	const id = `performance-${++performances}`, call = (c, extra = {}) => cameraCall("cameraPerformance", { id, call: c, ...extra });
	let raf = 0;
	const tick = () => {
		if (!call("active")) return;
		const framing = sample?.();
		if (framing) {
			const point = call("tick", { now: now(), framing });
			if (point) onFrame?.(point);
		}
		raf = requestAnimationFrame(tick);
	};
	return {
		start(range) {
			if (call("active")) return false;
			const first = sample?.();
			if (!first) return false;
			call("start", { range, now: now(), framing: first });
			raf = requestAnimationFrame(tick);
			return true;
		},
		stop() {
			if (!call("active")) return [];
			cancelAnimationFrame(raf);
			const last = sample?.();
			return call("stop", { now: now(), framing: last ?? null });
		},
		cancel() { cancelAnimationFrame(raf); call("cancel"); },
		get active() { return Boolean(call("active")); },
	};
}

let takes = 0;
/** use-rail-recording.jsx's take: the target turned by the locked mouse, the shown angle filtered on production time, the samples kept. */
export function createRailTake({ initial, perPixel, smoothing, start, end }) {
	const id = `rail-take-${++takes}`, call = (c, extra = {}) => cameraCall("railTake", { id, call: c, ...extra });
	call("start", { initial: { yaw: initial.yaw, pitch: initial.pitch }, perPixel, smoothing, start, end });
	return {
		/** The locked mousemove: `movementX`, `movementY`. */
		move: (dx, dy) => call("move", { dx, dy }),
		/** One drawn frame at the shot-local frame: `{ shown: { yaw, pitch } | null, done: null | "saved" | "discarded", samples? }`. */
		tick: (local, fps) => call("tick", { local, fps }),
		/** The samples kept so far (`{ yaw, pitch }` per offset from the take's start). */
		samples: () => call("samples"),
		/** Frees the take (each take is ended by its owner, saved or not). */
		end: () => call("end"),
	};
}

// The page's camera modes on the kernel view (lane page-modes: cc-view camera/page_modes.rs): Sculpt mode's turntable
// camera, the navigation pointer lock, a take holding the shot camera (the rail take shows its angle on it, a walked
// performance flies it), answered by the viewport's own session (the one install() is given), not this file's.
let mainView = null;

/** One mode call on the viewport's session; null when the kernel view is not open. */
export function modeCall(op, arg = {}) {
	if (!kernel || !mainView) return null;
	return kernel.view("view.camera", { view: mainView, op, args: [arg] }).value;
}

/** Sculpt mode's turntable on the viewport (`call`: open, busy, place, input, frame, state, close). */
export const sculptTurntable = (call, params = {}) => modeCall("sculptTurntable", { ...params, call });
/** FlyControls' navigation pointer lock (`call`: press, move, end, lost, change, error, refused, escape, unmount). */
export const navLock = (call, params = {}) => modeCall("navLock", { ...params, call });
/** App's `isInterrupted()` for the shot rigs: a take holds the shot camera. */
export const shotHold = (on) => modeCall("shotHold", { on: Boolean(on) });
/** The rail take's shown frame on the shot camera: position, YXZ pitch, yaw, roll, the lens. */
export const shotShow = (shown) => modeCall("shotShow", shown);
/** The shot camera as framingFromCamera reads it with the look angles: `{ camera: { position, fov }, look }`. */
export const shotLook = () => modeCall("shotLook");
/**
 * The shot camera as the page's readers read it (the hidden rig's three.js camera before): `{ position: { x, y, z },
 * fov, look: { yaw, pitch, roll } }` from the viewport session (shotLook), or null while the session is not open.
 */
export function shotCamera() {
	if (!kernel || !mainView) return null;
	const read = shotLook();
	if (!read?.camera?.position) return null;
	return { position: { ...read.camera.position }, fov: read.camera.fov, look: { ...read.look } };
}

/**
 * Stands the shot camera at `position` turned YXZ by `pitch`, `yaw`, `roll`, with lens `fov` degrees (what the page
 * wrote on the three.js camera: `position.copy`, `rotation.set`, `fov`), and asks the viewport for a paint. False
 * while the session is not open.
 */
export function placeShotCamera({ position, pitch = 0, yaw = 0, roll = 0, fov }) {
	if (!kernel || !mainView || !position) return false;
	shotShow({ position: [position.x, position.y, position.z], pitch, yaw, roll, fov: Number.isFinite(fov) ? fov : NaN });
	globalThis.__cozyclayKernelView?.repaint?.();
	return true;
}

/** FlyControls on the shot camera during a walked performance (`call`: start, input with `events`, frame with `dt`, end). */
export const walkEye = (call, params = {}) => modeCall("walkEye", { ...params, call });

/** The viewport's session: the mode calls above answer on it. */
export function install(ctx) {
	mainView = ctx?.view ?? null;
	const view = mainView;
	return () => { if (mainView === view) mainView = null; };
}
