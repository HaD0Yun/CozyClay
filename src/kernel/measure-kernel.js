// The page's measures of what the stage draws (describe's tops and parts, contact gaps, the box person probe's set,
// a rig character's bounds), answered by the viewport's kernel session: crate cc-measure page.rs, routed by the
// viewport module (crate cc-viewport) over the scene the session draws at its playhead. The session is the one
// view-shadow.js opened (globalThis.__cozyclayKernelView). Before it is open nothing is drawn, and every measure
// answers null: the callers then answer as the stage answers for a scene it has not drawn.
//   measureKernel(method, params) -> the method's result, or null (no open session, or the session refused)
//   globalThis.__cozyclayMeasureKernel: how many measures the kernel answered, per method (the measure's sign)

import { characterPlacement } from "./motion-input.js";

const counts = { tops: 0, gaps: 0, set: 0, column: 0, along: 0, front: 0, bounds: 0, attach: 0, refused: 0 };

/** The open viewport session's module and name, or null. */
function session() {
	const hook = globalThis.__cozyclayKernelView;
	if (!hook?.kernel || typeof hook.name !== "string" || !hook.info?.().opened) return null;
	return hook;
}

/** One `measure.*` method of the viewport session; null when no session is open or it refused. */
export function measureKernel(method, params = {}) {
	const hook = session();
	if (!hook) return null;
	try {
		const input = { view: hook.name, ...params };
		if (method === "measure.bounds") input.entity = characterPlacement(input.entity);
		const result = hook.kernel.view(method, input);
		const key = method.slice("measure.".length);
		if (key in counts) counts[key]++;
		globalThis.__cozyclayMeasureKernel = counts;
		return result;
	} catch (error) {
		counts.refused++;
		globalThis.__cozyclayMeasureKernel = counts;
		console.warn(`kernel measure ${method} was refused`, error);
		return null;
	}
}

