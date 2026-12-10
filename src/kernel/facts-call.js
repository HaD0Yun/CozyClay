// The model-facing facts the page measures, answered by the kernel: the viewport module's session-free fact methods
// (crate cc-measure page_facts.rs, routed by crate cc-viewport), one synchronous JSON call each. The fact modules
// (studio-geometry-facts.js, studio-relations.js, studio-local-frame.js, solid-contact.js, studio-lighting-check.js,
// box-person-path.js) only gather what the other modules give (a record as drawn, its world box, the posed points of
// the bounds port) and hand it over; no vector, turn or camera arithmetic is left on the page. The module is the one
// the viewport loads; Node reads it from disk.
//
// `withSessionCamera(state)`: with the kernel view on, no shot camera is mounted, so the page's state carries none;
// the viewport session's shot camera at the playhead stands in for it, read as App.jsx read the mounted one.
import { loadViewWasm } from "./view-wasm.js";
import { fovToFocalMm } from "../shot.js";

let kernel = null;
let reason = null;
try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's facts did not load: ${error?.message ?? error}`;
}

/** One fact method of the viewport module (`measure.*`); throws the module's refusal. */
export function factCall(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's facts did not load");
	return kernel.view(method, params);
}

/** How many fact reads took the shot camera from the kernel session (a QA count; the page-facts measure reads it). */
const counts = { sessionCamera: 0 };
export const factsKernelCounts = () => ({ ...counts });

/**
 * The studio camera App.jsx readStudioCamera made of the mounted shot camera ({ position, lookAt, focalMm, sensorId,
 * slate }), made of the kernel viewport session's shot camera (globalThis.__cozyclayKernelView, view-shadow.js), or
 * null when no session is open. lookAt is one metre along the camera's view direction.
 */
export function sessionShotCamera(filmback) {
	const shot = globalThis.__cozyclayKernelView?.camera?.("shot");
	if (!shot || !(shot.fov > 0)) return null;
	const position = shot.position.toArray(), quaternion = shot.quaternion.toArray();
	if (![...position, ...quaternion].every(Number.isFinite)) return null;
	const aim = factCall("measure.sessionCamera", { position, quaternion, fov: shot.fov });
	return { position: aim.position, lookAt: aim.lookAt, focalMm: fovToFocalMm(aim.fov, filmback?.sensorId, filmback?.aspectRatio), sensorId: filmback?.sensorId, slate: "Shot camera" };
}

/** `state` with the session's shot camera when it carries none and a kernel session is open; else `state` itself. */
export function withSessionCamera(state) {
	if (!state || state.camera) return state;
	const camera = sessionShotCamera(state.filmback);
	if (!camera) return state;
	counts.sessionCamera++;
	globalThis.__cozyclayFactsKernel = { sessionCamera: counts.sessionCamera };
	return { ...state, camera };
}

/** A studio camera as the kernel reads it: place, aim and the yaw a camera looking straight down or up keeps. */
export const aimOf = (camera) => (camera ? { position: camera.position, lookAt: camera.lookAt, ...(camera.yaw !== undefined ? { yaw: camera.yaw } : {}) } : null);

/** A world box as plain data ({ min, max }; a bounds answer may carry more). */
export const boxOf = (box) => (box ? { min: box.min, max: box.max } : null);
