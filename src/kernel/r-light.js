// verify_result's lighting check on the kernel (crate cc-viewport, r_light.rs and light_facts.rs), in place of the hidden
// three.js picture rig. The JS original drew the shot frame through App.jsx renderFrameBuffer (the rig's
// applyExportFrame: the frame posed, the shot camera parked on the framing of the shot that owns the frame) and read the
// light facts from the rig's stage scene while it stood as the frame drew it (stage-light-facts.js). Here the frame is
// the kernel's still of the page's document at that frame (src/kernel/capture-kernel.js, the export's device), drawn
// through the export camera of the shot that owns the frame, else through the shot camera as the viewport's session
// holds it, at the shot's output size and the Studio's toon setting, as App.jsx exportFrameRequest asks it; and the scene
// is what r_light.rs holds for that same still (the camera it was drawn through, its lights and its mesh groups), whose
// light facts light_facts.rs reads against the still's pixels (`scene.facts(request)`).
//
// A GPU read-back is asynchronous, so the check awaits the frame (studio-lighting-check.js lightingChecks answers a
// promise; verify_result answers when it settles, as it does for its motion checks).
// QA hook: `globalThis.__cozyclayKernelLight` (`counts`: frames, scenes; `last`: the last scene's sign, still, sizes
// and times in ms: document, draw, scene, facts).
import { loadExport, pageDocument } from "./bind/export.js";
import { openCapture, sessionShotCamera } from "./capture-kernel.js";
import { shotAtFrame } from "./camera-kernel.js";
import { SHOT_ASPECT_RATIOS } from "../shot.js";
import { WORLD } from "../world-scale.js";

/** The word the light reader's scene carries (r_light.rs `SIGN`). */
export const SIGN = "kernel-light-cc-gpu";
/** App.jsx TOON_LOOK_KEY: the storage key of the Studio's "Toon look" setting (on unless stored "0"). */
const TOON_KEY = "cozyclay.toon-look.v1";

const counts = { frames: 0, scenes: 0, last: null };
globalThis.__cozyclayKernelLight = {
	SIGN,
	get counts() { return { frames: counts.frames, scenes: counts.scenes }; },
	get last() { return counts.last; },
};

/** Whether the page can draw the lighting check's frame: an open project for the export's device to draw. */
export const canDrawLightingFrame = () => typeof globalThis.__cozyclayProject?.export === "function";

/** The Studio's "Toon look" setting as stage-finish-view.jsx reads it. */
function toonLook() {
	try { return globalThis.localStorage?.getItem(TOON_KEY) !== "0"; } catch { return true; }
}

/** The output size of each shot aspect (stage-startup-defaults.js SHOT_ASPECT_PRESETS, which loads three.js with it). */
const OUTPUT = Object.freeze({ "16:9": [1920, 1080], "2.39:1": [2390, 1000], "9:16": [1080, 1920], "1:1": [1080, 1080], "4:3": [1440, 1080], "12:7": [1536, 896], "fal 480P": [1664, 960] });

/** The shot's output (App.jsx `shotOutput`): the preset of the aspect whose ratio the filmback carries, else 16:9. */
function shotOutput(filmback) {
	const key = Object.keys(OUTPUT).find((name) => SHOT_ASPECT_RATIOS[name] === filmback?.aspectRatio) ?? "16:9";
	return { width: OUTPUT[key][0], height: OUTPUT[key][1] };
}

/** The still the rig drew for renderFrameBuffer(frame): App.jsx exportFrameRequest at the shot's output. */
export function lightingRequest(state) {
	const { width, height } = shotOutput(state.filmback);
	const owner = shotAtFrame(state.shotDocument?.shots ?? [], state.frame);
	const view = owner ? { view: "shot", shotId: owner.id } : { camera: sessionShotCamera(WORLD.cameraFar) };
	if (!owner && !view.camera) throw new Error("The shot camera is not available");
	return { frame: state.frame, ...view, width, height, toon: toonLook() };
}

/**
 * renderFrameBuffer(state.frame, null, inspect) on the kernel: the shot frame `{ data, width, height }` (RGBA rows
 * bottom first), after `inspect({ data, width, height, camera, scene })` has read the drawn scene (`camera`: the still's
 * `{ position, quaternion, fov, near, far }`; `scene.facts(request)`: light_facts.rs scene_facts against the still's
 * pixels). `document`: default the page's.
 */
export async function drawLightingFrame(state, inspect = null, document = null) {
	// the module throws its refusals as text: as errors, so the check's reason carries them
	try { return await drawFrame(state, inspect, document); } catch (error) { throw error instanceof Error ? error : new Error(String(error)); }
}

async function drawFrame(state, inspect, document) {
	const request = lightingRequest(state);
	const t0 = performance.now(), ms = {};
	const { module } = await loadExport();
	const text = document ?? await pageDocument();
	ms.document = performance.now() - t0;
	const held = await openCapture(text);
	let sceneId = null;
	try {
		const drawn = await held.draw(request);
		ms.draw = performance.now() - t0 - ms.document;
		counts.frames += 1;
		const { width, height } = drawn;
		if (inspect) {
			// the same document text, held by the export device for the scene's reading
			const handle = module.export_open(typeof text === "string" ? text : JSON.stringify(text));
			try { sceneId = module.light_scene_open(handle, JSON.stringify(request)); }
			finally { module.export_close(handle); }
			const nodes = JSON.parse(module.light_scene_nodes(sceneId));
			counts.scenes += 1;
			ms.scene = performance.now() - t0 - ms.document - ms.draw;
			counts.last = { sign: nodes.sign, still: nodes.still, lights: nodes.lights.length, meshes: nodes.meshes.length, ms };
			const kept = sceneId, data = drawn.data;
			const scene = { isKernelScene: true, facts: (request) => JSON.parse(module.light_scene_facts(kept, data, width, height, JSON.stringify(request))) };
			inspect({ data, width, height, camera: nodes.camera, scene });
			ms.facts = performance.now() - t0 - ms.document - ms.draw - ms.scene;
		}
		return { data: drawn.data, width, height };
	} finally {
		if (sceneId !== null) module.light_scene_close(sceneId);
		held.close();
	}
}
