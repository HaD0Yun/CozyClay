// verify_result's contact sheets and views drawn by the kernel (crate cc-viewport, r_visual.rs) on the preview
// renderer, in place of the hidden three.js picture rig (App.jsx renderFrameBuffer: stage-capture.jsx's export plate and
// renderView, and the ghost set's renderWithGhosts, both deleted). The kernel can compose a shot sheet on the GPU.
// Individual views still need their own pixels for trails and other annotations.
//
// `drawTile(module, handle, request, ghosts)`: one tile, RGBA rows bottom first (what the rig read back), as
// `{ data, width, height }`. `request` is a capture still (capture.rs `still_of`: frame, width, height, toon, and the
// export camera of the frame or a view's own camera, the bodies that block it faded); `ghosts` the take's poses around
// the frame (`{ characterId, take, settings, at }`, r_visual.rs `add_ghosts`); `document` the project document (JSON
// text; default the page's).
// QA hook: `globalThis.__cozyclayKernelVisual` (`counts`: tiles drawn, with ghosts, redrawn; `last`: the last record).
import { previewPixels, withPreview } from "./preview.js";

/** The word a sheet tile's record carries (r_visual.rs `SIGN`). */
const SIGN = "kernel-visual-cc-gpu";

const counts = { draws: 0, ghosted: 0, redrawn: 0, last: null };
globalThis.__cozyclayKernelVisual = {
	SIGN,
	get counts() { return { draws: counts.draws, ghosted: counts.ghosted, redrawn: counts.redrawn }; },
	get last() { return counts.last; },
};

// a request as JSON text, typed arrays (a take's rotations and tracks) written as number arrays
const requestText = (request) => JSON.stringify(request, (key, value) => (ArrayBuffer.isView(value) ? Array.from(value) : value));

// Open the assets and document once per sheet. Each export of the page carries
// a fresh savedAt, so comparing serialized documents misses even identical tiles.
// Keep the handle local to one request, including across async reads and retries.
export async function withVisualFrames({ captureDocument, shotOutput, exportFrameRequest, near, far, toon }, work) {
	return withPreview(await captureDocument(), (module, handle) => {
		const shot = frame => exportFrameRequest(frame, shotOutput);
		const render = (frame, view) => {
			const { width, height } = view?.output ?? shotOutput;
			const request = view ? { frame, camera: { position: view.eye, quaternion: view.quaternion, fov: view.fovDeg, near: view.near ?? near, far: view.far ?? far }, width, height, toon, fade: view.fade ?? [] } : shot(frame);
			return drawTile(module, handle, request, view?.ghosts);
		};
		return work(render, (frames, grid) => drawSheet(module, handle, frames.map(shot), grid));
	});
}

async function drawSheet(module, handle, requests, { columns, rows }) {
	if (!module.visual_sheet || !requests.length) return null;
	const body = requestText(requests);
	const draw = () => module.visual_sheet(handle, body, columns, rows);
	// If the device cannot run the sheet pass even after recovery, the caller
	// can still render separate tiles from this same open document.
	const bytes = await previewPixels(module, draw, counts).catch(() => null);
	if (bytes) {
		counts.draws += requests.length;
		counts.last = JSON.parse(module.visual_last());
	}
	return bytes;
}

/** One contact-sheet tile on the kernel (see the head of this file). */
async function drawTile(module, handle, request, ghosts) {
	const body = requestText(ghosts ? { ...request, ghosts } : request);
	const bytes = await previewPixels(module, () => module.visual_draw(handle, body), counts);
	const record = JSON.parse(module.visual_last());
	counts.draws += 1;
	if (record.ghosts) counts.ghosted += 1;
	counts.last = record;
	return { data: bytes, width: record.width, height: record.height };
}
