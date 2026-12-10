// The page's small readers beside the panels, answered by the viewport module (native/kernel crate cc-viewport,
// tr_assets.rs): Sculpt mode's part list, the agent's draft ghost (its state and colour), the tour's marks over the
// viewport (the cube's corners, world points on the page), verify_result's trace plot and the export's MP4 file.
// Every answer is synchronous: the module is loaded once, when this file is imported (Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";

const viewport = await loadViewWasm().catch((error) => ({ failed: error }));

/** One `studio.*` method of the module; throws with the module's words when it refuses or did not load. */
export function studioKernel(method, params = {}) {
	if (viewport.failed) throw new Error(`the viewport module did not load: ${viewport.failed?.message ?? viewport.failed}`);
	const response = viewport.call({ method, params });
	if (!response?.ok) throw Object.assign(new Error(response?.error?.message ?? "the viewport module gave no answer"), { code: response?.error?.code });
	return response.result;
}

/** Sculpt mode's part rows ({ id, shape, depth, parent, mirror, cutter }), parents before children in recipe order. */
export const sculptPartTree = (recipe) => studioKernel("studio.sculptPartTree", { recipe: recipe ?? null });

/** The draft ghost's constants ({ color, opacityShown, fadeMs, staleMs }), read once. */
export const DRAFT_GHOST = viewport.failed ? Object.freeze({ color: null }) : Object.freeze(studioKernel("studio.draftGhost"));

/** The draft ghost at `now` (ms): { shown, opacity, frame } (cc-view page/draft_ghost.rs). */
export function draftGhostState(draft, now) {
	// only what the state reads: a take's tracks would be written out on every frame of the page otherwise
	const take = draft?.take, read = draft && typeof draft === "object"
		? { at: draft.at, installed: draft.installed, ended: draft.ended, take: take && typeof take === "object" ? { schema: take.schema, frameCount: take.frameCount, fps: take.fps } : take }
		: null;
	const { shown, opacity, frame } = studioKernel("studio.draftGhost", { draft: read, now });
	return { shown, opacity, frame };
}

/** The corners of the first shown cube among `objects` in the world, or null. */
export const cubeCorners = (objects) => studioKernel("studio.cubeCorners", { objects: Array.isArray(objects) ? objects : [] });

/** World points on the page through `camera` (matrixWorld and projectionMatrix elements) in `pane` (a DOMRect):
 *  { left, top, width, height } in page pixels, or null (a point behind the camera, all off the pane). */
export function screenRect(camera, pane, points) {
	return studioKernel("studio.screenRect", {
		world: Array.from(camera.matrixWorld.elements), projection: Array.from(camera.projectionMatrix.elements),
		pane: { left: pane.left, top: pane.top, width: pane.width, height: pane.height }, points,
	});
}

/** verify_result's trace plot: { data, width, height }, RGBA rows bottom first. */
export function traceRgba(series, [lo, hi], { width = 960, height = 360, marks = [] } = {}) {
	if (viewport.failed) throw new Error(`the viewport module did not load: ${viewport.failed?.message ?? viewport.failed}`);
	const data = viewport.trace(JSON.stringify({ series, range: [lo, hi], width, height, marks: marks.map((f) => (typeof f === "number" ? f : null)) }));
	return { data, width, height };
}

/** The MP4 file of WebCodecs chunks ({ data, type, timestamp, duration }) as bytes. */
export function muxMp4({ chunks, codec, description, width, height }) {
	if (viewport.failed) throw new Error(`the viewport module did not load: ${viewport.failed?.message ?? viewport.failed}`);
	const total = chunks.reduce((sum, chunk) => sum + chunk.data.byteLength, 0), data = new Uint8Array(total);
	let at = 0;
	for (const chunk of chunks) { data.set(chunk.data, at); at += chunk.data.byteLength; }
	const meta = { codec, width, height, chunks: chunks.map((c) => ({ size: c.data.byteLength, type: c.type, timestamp: c.timestamp, duration: c.duration })) };
	return viewport.mux(JSON.stringify(meta), data, description ?? new Uint8Array(0));
}
