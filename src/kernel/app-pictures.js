// The page's exports and captures drawn by the app (native/app, native_pictures.rs) when the page runs inside its
// window: the same Rust draws the same frames from the same document, on this machine's GPU instead of WebGPU in the
// page, and the system's encoder makes the video. In a browser tab inApp() is false and nothing here is called.
// Each function answers null when the app refuses (the reason goes to the console): the caller then draws it the
// page's way, so an export never fails because of the app.
import { appCall } from "./app-host.js";
import { flush } from "./app-stage.js";
import { settleSceneAssets } from "./sh-assets.js";
import { launchValues } from "./bind/launch.js";
import { pageOverlays } from "./bind/export.js";

/** Base64 text to bytes. */
function bytesOf(text) {
	const binary = atob(text);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
	return bytes;
}

/** What every picture hands over besides its own params: the launch look and the overlay settings the page draws with. */
const shared = () => ({ launch: launchValues(), overlays: pageOverlays() });

async function ask(method, params, what) {
	try {
		// Queue file uploads ahead of the snapshot requested by the export worker.
		const settings = shared();
		await settleSceneAssets();
		flush();
		return await appCall(method, { ...params, ...settings });
	} catch (error) {
		console.warn(`[cozyclay] the app did not draw the ${what}; the page draws it:`, error?.message ?? error);
		return null;
	}
}

/**
 * The video export (App.jsx runKernelShotExport) drawn by the app: `document` (JSON text) over the inclusive frame
 * range through `view` at `width` x `height`, `fps`, `toon`. Answers what exportOffscreenVideo answers (with the
 * file as `blob`), or null.
 */
export async function appVideo({ document, startFrame, endFrame, fps, width, height, view = "timeline", shotId = null, toon = true }) {
	// Older shells can opt out up front. A missing system codec can also refuse the request below.
	if (globalThis.window?.__COZYCLAY_APP__?.nativeVideo === false) return null;
	const made = await ask("native.video", { document, startFrame, endFrame, fps, width, height, view, shotId, toon }, "video");
	if (!made?.mp4) return null;
	const { mp4, sign, renderer, encoder, ms, bytes, ...result } = made;
	console.info(`[cozyclay] video drawn by the app: ${result.frameCount} frames on ${renderer?.backend ?? "?"} (${renderer?.adapter ?? "?"}), ${encoder}, ${ms?.total ?? "?"} ms`);
	return { ...result, blob: new Blob([bytesOf(mp4)], { type: "video/mp4" }), drawnBy: { sign, renderer, encoder, ms } };
}

/**
 * One colour still (capture-kernel.js `openCapture(...).draw(request)`, then rowsToPng) drawn by the app: a PNG data
 * URL, or null.
 */
export async function appStillPng({ document, request }) {
	const made = await ask("native.still", { document, request }, "still");
	return made?.png ? `data:image/png;base64,${made.png}` : null;
}
