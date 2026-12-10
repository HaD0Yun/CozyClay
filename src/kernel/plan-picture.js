// The Top View the Studio agent reads (verify_result visual "plan", capture_plan_png): the kernel's plan diagram
// (crate cc-viewport, shots.rs `plan_picture` over tool_picture/plan_diagram.rs), drawn on the CPU from the editor
// state the page hands it: grid, footprints, cast, every shot camera, the current shot's action line and the blocked
// sight lines (measured on the scene the viewport session holds). The module is loaded when this file is first
// imported (the same instance the viewport uses).
import { loadViewWasm } from "./view-wasm.js";
import { plan_picture as modulePlanPicture } from "./viewport/cc_viewport.js";

let reason = null;

try {
	await loadViewWasm();
} catch (error) {
	reason = `the kernel's plan picture did not load: ${error?.message ?? error}`;
}

/**
 * The plan as RGBA rows top first (`width` x `height`): `request` is { frame, frameCount, objects, characters, shots,
 * camera: { position, lookAt } | null, width, height, currentShotId, aspect, figure }.
 */
export function planPictureRgba(request) {
	if (reason) throw new Error(reason);
	return modulePlanPicture(JSON.stringify(request));
}
