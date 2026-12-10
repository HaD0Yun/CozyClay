// verify_result's contact sheets and views drawn by the kernel (crate cc-viewport, r_visual.rs) on the export's WebGPU
// device, in place of the hidden three.js picture rig (App.jsx renderFrameBuffer: stage-capture.jsx's export plate and
// renderView, and the ghost set's renderWithGhosts, both deleted). The rig drew a tile synchronously; a GPU read-back is not, so
// studio-motion-visual.js now awaits every tile before it lays the sheet out (verify_result's answer already waits for
// its motion checks the same way).
//
// `renderVisualTile(request, { ghosts, document })`: one tile, RGBA rows bottom first (what the rig read back), as
// `{ data, width, height }`. `request` is a capture still (capture.rs `still_of`: frame, width, height, toon, and the
// export camera of the frame or a view's own camera, the bodies that block it faded); `ghosts` the take's poses around
// the frame (`{ characterId, take, settings, at }`, r_visual.rs `add_ghosts`); `document` the project document (JSON
// text; default the page's).
// QA hook: `globalThis.__cozyclayKernelVisual` (`counts`: tiles drawn, with ghosts, redrawn; `last`: the last record).
import { loadExport, pageDocument } from "./bind/export.js";

/** The word a sheet tile's record carries (r_visual.rs `SIGN`). */
export const SIGN = "kernel-visual-cc-gpu";

const counts = { draws: 0, ghosted: 0, redrawn: 0, last: null };
globalThis.__cozyclayKernelVisual = {
	SIGN,
	get counts() { return { draws: counts.draws, ghosted: counts.ghosted, redrawn: counts.redrawn }; },
	get last() { return counts.last; },
};

/** Whether RGBA bytes hold no pixel with any opacity (capture-kernel.js: a draw of a device the browser lost). */
function emptyPicture(bytes) {
	for (let i = 3; i < bytes.length; i += 4) if (bytes[i]) return false;
	return true;
}

// a request as JSON text, typed arrays (a take's rotations and tracks) written as number arrays
const requestText = (request) => JSON.stringify(request, (key, value) => (ArrayBuffer.isView(value) ? Array.from(value) : value));

// The document the last tile drew, held open: a sheet's tiles draw one document in turn, opened once.
let held = null;

async function documentHandle(module, text) {
	if (held?.text === text) return held.handle;
	if (held) module.export_close(held.handle);
	held = null;
	const handle = module.export_open(text);
	held = { text, handle };
	return handle;
}

/** One contact-sheet tile on the kernel (see the head of this file). */
export async function renderVisualTile(request, { ghosts = null, document = null } = {}) {
	const { module } = await loadExport();
	const text = document ? (typeof document === "string" ? document : JSON.stringify(document)) : await pageDocument();
	const handle = await documentHandle(module, text);
	const body = requestText(ghosts ? { ...request, ghosts } : request);
	// the module refuses with a bare string: thrown on as an Error, so verify_result's refusal carries its words
	const draw = () => module.visual_draw(handle, body).catch((error) => { throw error instanceof Error ? error : new Error(String(error)); });
	let bytes = null;
	try { bytes = await draw(); } catch { bytes = null; }
	// a colour picture is opaque wherever it is drawn: an empty one, or a refused draw, is a draw of a device the
	// browser lost (a shared GPU out of memory); it is drawn once more on a device opened anew (capture-kernel.js)
	if (!bytes || emptyPicture(bytes)) {
		counts.redrawn += 1;
		module.export_reset();
		await module.export_start();
		bytes = await draw();
		if (emptyPicture(bytes)) throw new Error("The kernel's renderer drew an empty frame");
	}
	const record = JSON.parse(module.visual_last());
	counts.draws += 1;
	if (record.ghosts) counts.ghosted += 1;
	counts.last = record;
	return { data: bytes, width: record.width, height: record.height };
}
