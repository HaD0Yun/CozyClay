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
import * as cutsJs from "../../cuts.js";
import * as lensJs from "../../shot-lens.js";

const SESSION = "camera-modules";
// A camera the viewport session is opened with; these calls never read it.
const EYE = { type: "PerspectiveCamera", position: [0, 1.6, 5], quaternion: [0, 0, 0, 1], up: [0, 1, 0], near: 0.1, far: 1000, zoom: 1, fov: 45, aspect: 16 / 9 };

let kernel = null;
let reason = null;
let calls = 0;

/** Use `module` ({ view(method, params) }) for the camera calls: opens this slot's session and checks that it answers. */
export function useCameraKernel(module) {
	module.view("view.open", { view: SESSION, setup: {}, state: { cameras: { editor: EYE } } });
	module.view("view.camera", { view: SESSION, op: "initialShots", args: [] });
	kernel = module;
	reason = null;
	return module;
}

try {
	useCameraKernel(await loadViewWasm());
} catch (error) {
	// TRANSITION (listed in the lane's handoff): the committed viewport module predates view.camera until the page
	// module is rebuilt (bind-input / the join); until then the calls below answer from the JS modules. The join deletes
	// this fallback with the rebuild.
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
	while (args.length && args[args.length - 1] === undefined) args.pop();
	calls++;
	return kernel.view("view.camera", { view: SESSION, op, args, ids: idsFor(op, args), stamp: Date.now().toString(36) }).value;
}

const JS = { ...cutsJs, ...lensJs };
/** The call `op` answered by the kernel (the JS module while the kernel is not loaded); `keep` shares the answer with an argument. */
function bound(op, keep = (args, out) => share(args[0], out)) {
	return (...args) => (kernel ? keep(args, cameraCall(op, ...args)) : JS[op](...args));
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

/** Nothing per viewport: the calls above answer from the module's load. */
export function install() {
	return null;
}
