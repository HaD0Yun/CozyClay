// verify_result's closeup drawn by the kernel (crate cc-viewport, r_close.rs) on the preview renderer, in place of
// the hidden three.js picture rig's `within` pass (stage-capture.jsx renderView, studio-closeup.js). The rig's pass was
// synchronous: it staged its three.js scene and read each pane back at once. A GPU read-back is not, so the closeup
// now awaits each pane (studio-closeup.js, and its callers up to verify_result's answer, which already waits for its
// motion checks).
//
// `renderCloseupFrame(frame, view, options)` is App.jsx renderFrameBuffer for a view with `within`: the page's document
// at `frame` is held for the pass, and `view.within(stage)` runs with
//   - `stage.box(ids)`: the drawn box of those records at the frame (studio-closeup.js `drawnBox`), or null;
//   - `stage.shoot(cam, { only, standIn })`: one pane at `view.output` through `cam` ({ eye, quaternion, fovDeg, near,
//     far }), the records `only` drawn alone of the document's records and no figure, the stand-in `{ height, at,
//     shown }` beside them: RGBA rows bottom first, as the rig read them back.
// It answers `{ data, width, height }` with what `within` answered as `data` (as the rig's renderFrameBuffer did).
// QA hook: `globalThis.__cozyclayKernelClose` (`counts`: panes drawn, boxes measured, redrawn; `last`: the last record).
import { previewPixels, withPreview } from "./preview.js";

/** The word a closeup pane's record carries (r_close.rs `SIGN`). */
const SIGN = "kernel-closeup-cc-gpu";

const counts = { draws: 0, boxes: 0, redrawn: 0, last: null };
globalThis.__cozyclayKernelClose = {
	SIGN,
	get counts() { return { draws: counts.draws, boxes: counts.boxes, redrawn: counts.redrawn }; },
	get last() { return counts.last; },
};

/**
 * The closeup's pass on the kernel. `options`: `toon` (the Studio's view setting), `document` (JSON text or a
 * document; default the page's).
 */
export async function renderCloseupFrame(frame, view, { toon = true, document = null } = {}) {
	return withPreview(document, async (module, handle) => {
		const output = view.output;
		const stage = {
			box(ids) {
				counts.boxes += 1;
				return JSON.parse(module.close_box(handle, JSON.stringify({ frame, ids: [...ids] })));
			},
			async shoot(cam, { only = [], standIn = null } = {}) {
				const request = JSON.stringify({ frame, width: output.width, height: output.height, toon, camera: { position: cam.eye, quaternion: cam.quaternion, fov: cam.fovDeg, near: cam.near, far: cam.far }, only: [...only], standIn });
				const bytes = await previewPixels(module, () => module.close_draw(handle, request), counts);
				counts.draws += 1;
				counts.last = JSON.parse(module.close_last());
				return bytes;
			},
		};
		return { data: await view.within(stage), width: output.width, height: output.height };
	});
}
