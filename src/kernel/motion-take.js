// A compiled take held by the kernel and the reads verify_result's visuals make of it (src/studio-motion-visual.js):
// the `motion.v3.take*` and `motion.v3.view*` methods of the kernel module (crate cc-kernel motion_take_handle.rs over
// cc-motion's v3 ports of motion3/views.js, beats.js, sightline.js, refs.js, shot-framing.js placedOut and lenient.js
// clampFrames). One synchronous JSON call each; the module is loaded when this file is first imported.
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";
import { takeInput } from "./motion-input.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadKernelWasm();
} catch (error) {
	reason = `the kernel's motion functions did not load: ${error?.message ?? error}`;
}

function call(name, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's motion functions did not load");
	return kernelResult(kernel.call({ method: `motion.v3.${name}`, params }));
}

const { hiddenShare, traceColors } = kernel ? call("takeConstants", {}) : { hiddenShare: 0.5, traceColors: [] };
/** Share of the body hidden at which the character counts as hidden from a camera (sightline.js HIDDEN_SHARE). */
export const HIDDEN_SHARE = hiddenShare;
/** The trace and trail colours, in order (beats.js TRACE_COLORS). */
export const TRACE_COLORS = Object.freeze(traceColors);

/**
 * The installed take compiled again by the kernel (leniently, on its rig at the size it was made for, in the scene of
 * `records`): { handle } to read with the functions below and close, { skip: true } when it is not a take the kernel
 * compiles (look at the next subject), or { reason } when it does not compile.
 */
export function openTake(take, { model, records }) {
	const answer = call("takeOpen", { take: takeInput(take), model: model ?? null, records: records ?? [] });
	return answer.handle == null ? (answer.skip ? { skip: true } : { reason: answer.reason ?? "the take did not compile" }) : { handle: answer.handle };
}
export const closeTake = handle => void call("takeClose", { handle });

/** [{ f, p }]: the path of a ref over frames lo..hi where it is known. */
export const trailPoints = (handle, ref, range) => call("takeTrailPoints", { handle, ref, range }).points;
/** One camera per view name over `frames`, framed on the focus refs (else the character) and the trails' points. */
export const viewCameras = (handle, { views, frames, focus = [], trails = [], aspect = 1 }) => call("takeViewCameras", { handle, views, frames, focus, trails: trails.map(t => t.points), aspect }).cameras;
/**
 * What hides the character from eye at frame: { share, by }, the focus refs' middles counted too. place: a character
 * ({ x, y, z, rot, scale, bodyScale }) to read the joints where the stage draws it (placedOut); records: the Studio
 * records whose solids are tested (default: those the take was compiled in).
 */
export const blockersAt = (handle, eye, frame, { focus = [], place, records } = {}) => call("takeBlockersAt", { handle, eye, frame, focus, ...(place ? { place } : {}), ...(records ? { records } : {}) });
/** Up to `count` sheet frames in range (beats.js beatFrames): { frames, picks }; handle null: the even frames. */
export const beatFrames = (handle, range, even, count) => call("takeBeatFrames", { handle: handle ?? null, range, even, ...(count ? { count } : {}) });
/** { range, series, marks }: the trace's series over range and its marks (beat starts, grabs and releases). */
export const traceSeries = (handle, range) => call("takeTraceSeries", { handle, range });
/** A ref checked against the take's spec, rig and scene: null when it is good, else the message. */
export const checkRef = (handle, at, ref) => {
	const answer = call("takeCheckRef", { handle, at, ref });
	return answer.ok ? null : answer.message;
};

/** A view camera at a frame (a riding view moved by its focus's travel there). */
export const cameraAt = (camera, frame) => call("viewCameraAt", { camera, frame }).camera;
/** Pixel [x, y] of each world point (y from the bottom row), null where it is behind the camera. */
export const projectPoints = (camera, points, width, height) => call("viewProject", { camera, points, width, height }).pixels;
/** The views a sheet renders and the one added: { views, added: { view, reason } | null }. */
export const depthViews = views => call("viewDepth", { views });
/** Sheet frames pulled into lo..hi, in order, each once: { frames, adjusted? }. */
export const clampFrames = (frames, range) => call("clampFrames", { frames, range });
