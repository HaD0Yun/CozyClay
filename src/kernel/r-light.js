// verify_result's lighting check on the kernel (crate cc-viewport, r_light.rs), in place of the hidden three.js picture
// rig. The JS original drew the shot frame through App.jsx renderFrameBuffer (the rig's applyExportFrame: the frame
// posed, the shot camera parked on the framing of the shot that owns the frame) and read the light facts from the rig's
// stage scene while it stood as the frame drew it (stage-light-facts.js). Here the frame is the kernel's still of the
// page's document at that frame (src/kernel/capture-kernel.js, the export's device), drawn through the export camera of
// the shot that owns the frame, else through the shot camera as the viewport's session holds it, at the shot's output
// size and the Studio's toon setting, as App.jsx exportFrameRequest asks it; and the scene is what r_light.rs answers
// for that same still: the camera it was drawn through, its lights and its meshes, each mesh group answering a ray
// through the kernel in the shape of the three.js nodes stage-light-facts.js traverses.
//
// A GPU read-back is asynchronous, so the check awaits the frame (studio-lighting-check.js lightingChecks answers a
// promise; verify_result answers when it settles, as it does for its motion checks).
// QA hook: `globalThis.__cozyclayKernelLight` (`counts`: frames, scenes, rays; `last`: the last scene's sign, still,
// sizes, rays and times in ms: document, draw, scene, facts).
import { loadExport, pageDocument } from "./bind/export.js";
import { openCapture, sessionShotCamera } from "./capture-kernel.js";
import { Matrix4, PerspectiveCamera, Quaternion } from "./facts-kernel.js";
import { shotAtFrame } from "./camera-kernel.js";
import { SHOT_ASPECT_RATIOS } from "../shot.js";
import { WORLD } from "../world-scale.js";

/** The word the light reader's scene carries (r_light.rs `SIGN`). */
export const SIGN = "kernel-light-cc-gpu";
/** App.jsx TOON_LOOK_KEY: the storage key of the Studio's "Toon look" setting (on unless stored "0"). */
const TOON_KEY = "cozyclay.toon-look.v1";

const counts = { frames: 0, scenes: 0, rays: 0, last: null };
globalThis.__cozyclayKernelLight = {
	SIGN,
	get counts() { return { frames: counts.frames, scenes: counts.scenes, rays: counts.rays }; },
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

const matrixOf = (elements) => { const m = new Matrix4(); for (let i = 0; i < 16; i++) m.elements[i] = elements[i]; return m; };
const translation = ([x, y, z]) => matrixOf([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]);
const layer0 = { mask: 1, test(layers) { return (this.mask & layers.mask) !== 0; } };

/** A drawn light as stage-light-facts.js reads a three.js light: kind, layer, marks, world place, aim, level, range,
 * cone, shadow switch and the shadow camera as the draw left it (its matrices already updated). */
function lightNode(entry) {
	const isPointLight = entry.type === "PointLight", isSpotLight = entry.type === "SpotLight", isDirectionalLight = entry.type === "DirectionalLight";
	const shadow = entry.shadow ? { camera: { near: entry.shadow.near, far: entry.shadow.far }, matrix: matrixOf(entry.shadow.matrix), updateMatrices() {} } : { camera: { near: 0.5, far: 500 }, matrix: new Matrix4(), updateMatrices() {} };
	return {
		isPointLight, isSpotLight, isDirectionalLight, layers: layer0,
		userData: { ...(entry.owner && typeof entry.owner === "object" ? entry.owner : {}), aimFound: entry.aimFound },
		matrixWorld: translation(entry.position), updateWorldMatrix() {},
		intensity: entry.intensity, ...(isDirectionalLight ? {} : { distance: entry.distance }), angle: entry.angle,
		castShadow: entry.castShadow, target: { matrixWorld: translation(entry.target ?? [0, 0, 0]) }, shadow,
	};
}

/** A group of drawn meshes (one owner, one pair of shadow switches) as a three.js mesh that answers a ray with the
 * kernel's (r_light.rs `LightScene::ray`, three's Mesh.raycast over each triangle). */
function meshNode(module, sceneId, group, entry) {
	return {
		isMesh: true, layers: layer0, castShadow: entry.castShadow, receiveShadow: entry.receiveShadow,
		userData: entry.owner && typeof entry.owner === "object" ? entry.owner : {}, parent: null,
		raycast(raycaster, intersects) {
			const { origin: o, direction: d } = raycaster.ray;
			counts.rays += 1;
			const distance = module.light_scene_ray(sceneId, group, o.x, o.y, o.z, d.x, d.y, d.z);
			if (distance >= 0 && distance >= raycaster.near && distance <= raycaster.far) intersects.push({ distance, object: this });
		},
	};
}

/** The camera a still was drawn through, as the rig handed the shot camera (its place, turn, lens and planes). */
function stillCamera(camera, width, height) {
	const view = new PerspectiveCamera(camera.fov, width / height, camera.near, camera.far);
	view.position.set(camera.position[0], camera.position[1], camera.position[2]);
	view.quaternion.copy(new Quaternion(camera.quaternion[0], camera.quaternion[1], camera.quaternion[2], camera.quaternion[3]));
	view.updateMatrixWorld(true);
	return view;
}

/**
 * renderFrameBuffer(state.frame, null, inspect) on the kernel: the shot frame `{ data, width, height }` (RGBA rows
 * bottom first), after `inspect({ data, width, height, camera, scene })` has read the drawn scene (`scene`:
 * `{ traverseVisible(visit), traverse(visit) }` over the drawn lights and mesh groups). `document`: default the page's.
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
			const all = [...nodes.lights.map(lightNode), ...nodes.meshes.map((entry, group) => meshNode(module, sceneId, group, entry))];
			const scene = { isKernelScene: true, traverseVisible(visit) { for (const node of all) visit(node); }, traverse(visit) { for (const node of all) visit(node); } };
			const rays = counts.rays;
			inspect({ data: drawn.data, width, height, camera: stillCamera(nodes.camera, width, height), scene });
			ms.facts = performance.now() - t0 - ms.document - ms.draw - ms.scene;
			counts.last.rays = counts.rays - rays;
		}
		return { data: drawn.data, width, height };
	} finally {
		if (sceneId !== null) module.light_scene_close(sceneId);
		held.close();
	}
}
