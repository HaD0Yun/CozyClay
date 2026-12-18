// The three.js math App.jsx did itself, answered by the kernel: the viewport module's `app.*` methods (crate
// cc-viewport, app_math.rs, over cc-view's three.js math), one synchronous JSON call each. The module is loaded when
// this file is first imported (the same instance the viewport uses; Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's page math did not load: ${error?.message ?? error}`;
}

function app(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's page math did not load");
	return kernel.view(method, params);
}
const elements = matrix => Array.from(matrix?.elements ?? matrix);

/**
 * Where the ray through the pane point `pointer` ({ x, y } in -1..1, y up) of a perspective camera (`{ matrixWorld,
 * projectionMatrix }`, each a Matrix4 or its 16 elements) meets the ground (y = 0): { x, y, z }, or null.
 */
export const groundHit = (camera, pointer) => app("app.groundHit", { camera: { matrixWorld: elements(camera.matrixWorld), projectionMatrix: elements(camera.projectionMatrix) }, x: pointer.x, y: pointer.y });

/**
 * The world box of a prop's local box (its footprint, from the floor up to its height): { min, max }. `place`: the
 * prop's numbers ({ x, y, z, rotX, rot, rotZ in degrees, scaleX, scaleY, scaleZ }), carried by `frame` (a Matrix4 or
 * its 16 elements) when given; or `matrix`, the prop's world matrix, instead of both.
 */
export function boxBounds({ place = null, frame = null, matrix = null, footprint, height }) {
	const min = [-footprint.width / 2, 0, -footprint.depth / 2], max = [footprint.width / 2, height, footprint.depth / 2];
	if (matrix) return app("app.boxBounds", { matrix: elements(matrix), min, max });
	return app("app.boxBounds", {
		...(frame ? { frame: elements(frame) } : {}),
		position: [place.x, place.y ?? 0, place.z], rotationDeg: [place.rotX ?? 0, place.rot ?? 0, place.rotZ ?? 0],
		scale: [place.scaleX, place.scaleY, place.scaleZ], min, max,
	});
}

/** A camera quaternion ([x, y, z, w]) as its look angles in radians, order YXZ: { x: pitch, y: yaw, z: roll }. */
export const lookAngles = quaternion => app("app.lookAngles", { quaternion: Array.from(quaternion) });
