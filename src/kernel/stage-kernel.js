// The stage's answers in the page, from the viewport module (native/kernel crate cc-viewport, stage.rs): what the JS
// stage modules answered before (coplanar-depth.js, effects/state.js, render-passes.js, depth-plate.js,
// stage-hdr-image.js, gl-recovery-machine.js). The module is the one the viewport loads (view-wasm.js), so it holds no
// state of its own beside the viewport's session. A synchronous answer (`coplanarConflicts`, `effectState`) needs
// the module loaded: the page loads it when it opens the viewport, and Node loads it when this file is imported.
import * as viewportModule from "./viewport/cc_viewport.js";
import { loadViewWasm } from "./view-wasm.js";

let ready = false;
const loading = loadViewWasm().then((loaded) => { ready = true; return loaded; }, (error) => { console.warn("stage kernel: the viewport module did not load", error); return null; });

/** The viewport module, loaded. */
export async function stageModule() {
	await loading;
	if (!ready) throw new Error("The viewport module did not load");
	return viewportModule;
}

/** One `stage.*` method of the module, or null while the module is not loaded. Throws the module's refusal. */
function stage(method, params) {
	let text;
	// before the module is loaded its glue has no instance to call
	try { text = viewportModule.call(JSON.stringify({ id: 0, method, params })); } catch { return null; }
	const response = JSON.parse(text);
	if (response?.ok) return response.result;
	throw new Error(response?.error?.message ?? `${method} gave no answer`);
}

/** coplanar-depth.js `coplanarConflicts(objects)`: same-facing faces of two records in one plane, named (stage.rs). */
export const coplanarConflicts = (objects) => (Array.isArray(objects) && objects.length >= 2 ? stage("stage.coplanarConflicts", { objects }) ?? [] : []);

/** effects/state.js `withEffectState(row, frame, objects)`: an inspect_studio row of an effect record with `effect` (its
 * particles at `frame`, measured in the viewport session's take with its posed cast) added. */
export function withEffectState(row, frame, objects) {
	if (row?.renderer !== "effect") return row;
	const view = globalThis.__cozyclayKernelView?.info?.().opened ? globalThis.__cozyclayKernelView.name : null;
	const effect = stage("stage.effectState", { objects, id: row.id, frame, ...(view ? { view } : {}) });
	return effect ? { ...row, effect } : row;
}

/** render-passes.js `passFileName(kind)`: `blocking-frame-depth.png`; throws for a pass the page has not. */
export async function passFileName(kind) {
	await stageModule();
	return stage("stage.passFileName", { kind });
}

/** depth-plate.js `PLATE_PASS`: the pass a plate is made from (the capture's request options). */
export const PLATE_PASS = Object.freeze({ depthCurve: "ratio", precise: true });

/** depth-plate.js `surveyedDepthPlate(size, startFrame, endFrame, draw, after)`: a shot's plate maker with its tone
 * curve made from a pre-pass over about 120 of its frames (the last one always). Answers `{ bytes(half), close() }`. */
export async function surveyedDepthPlate(size, startFrame, endFrame, draw, after = null) {
	const module = await stageModule();
	const handle = module.stage_plate_open(size.width, size.height), stride = Math.max(1, Math.ceil((endFrame - startFrame + 1) / 120));
	try {
		for (let frame = startFrame; frame <= endFrame; frame = frame < endFrame ? Math.min(endFrame, frame + stride) : frame + 1) {
			module.stage_plate_survey(handle, await draw(frame));
			await after?.(frame);
		}
		module.stage_plate_settle(handle);
	} catch (error) {
		module.stage_plate_close(handle);
		throw error;
	}
	return { bytes: (half) => module.stage_plate_bytes(handle, half), close: () => module.stage_plate_close(handle) };
}

/** depth-plate.js `depthRangeOverFrames(startFrame, endFrame, near, curve, draw, after)`: `{ near, far }`. */
export async function depthRangeOverFrames(startFrame, endFrame, near, curve, draw, after = null) {
	const module = await stageModule();
	const handle = module.stage_counts_open();
	try {
		for (let frame = startFrame; frame <= endFrame; frame += 1) {
			module.stage_counts_add(handle, await draw(frame));
			await after?.(frame);
		}
	} catch (error) {
		module.stage_counts_range(handle, near, curve);
		throw error;
	}
	const [rangeNear, far] = module.stage_counts_range(handle, near, curve);
	return { near: rangeNear, far };
}

/** depth-plate.js `createDepthSoftener(width, height, DEPTH_SOFTEN_PX x height / 1080)`: `(frame, rgba) => rgba`. */
export async function depthSoftener(width, height) {
	const module = await stageModule();
	return (frame, rgba) => module.stage_soften(width, height, rgba);
}

/** depth-plate.js `depthStill(pass, size, toDataUrl)`: one frame's depth plate from its own surfaces. */
export async function depthStill(pass, size, toDataUrl) {
	const half = await pass(PLATE_PASS);
	if (!half) return null;
	const plate = await surveyedDepthPlate(size, 0, 0, async () => half);
	try { return toDataUrl(plate.bytes(half)); } finally { plate.close(); }
}

/** stage-hdr-image.js `decodeEnvironment`'s answer the import keeps: `{ width, height, horizon, brightest }` of a
 * Radiance file (decoded by the module) or of an LDR picture (decoded by the browser, fitted and analysed by the
 * module). An OpenEXR file is not decoded (the module has no decoder for it): null. Throws on a malformed file. */
export async function environmentAnalysis({ type, bytes }) {
	const module = await stageModule();
	if (type === "image/vnd.radiance") return JSON.parse(module.stage_hdr_radiance(new Uint8Array(bytes)));
	if (type === "image/x-exr") return null;
	const bitmap = await createImageBitmap(new Blob([bytes], { type }));
	try {
		const width = Math.min(2048, bitmap.width), height = Math.max(1, Math.round((bitmap.height * width) / bitmap.width));
		const canvas = new OffscreenCanvas(width, height), context = canvas.getContext("2d");
		context.drawImage(bitmap, 0, 0, width, height);
		return JSON.parse(module.stage_hdr_picture(width, height, new Uint8Array(context.getImageData(0, 0, width, height).data.buffer)));
	} finally {
		bitmap.close?.();
	}
}

/** gl-recovery-machine.js `createGlRecovery` on the module (stage.rs `Recovery`) for one viewport: each event answers
 * `{ lost, restored, status?, waitMs?, report? }`. */
export const recoveryStep = (view, event, now = Date.now()) => stage("stage.recovery", { view, event, now });

/** Whether the browser took the viewport's WebGPU device away (web.rs `gpu_lost`). */
export function gpuLost() {
	try { return viewportModule.gpu_lost(); } catch { return false; }
}
