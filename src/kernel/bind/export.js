// Bind slot "export" (index.js, native/kernel/PORT-BIND.md). Owner: lane bind-export.
// The final picture and video drawn by the kernel's renderer in the page: the viewport module's export entry points
// (crate cc-viewport, export.rs) draw each frame of the page's project document through the picture chain (the same
// list the kernel's video draws: picture.rs, with the text cards' lettering) on the page's WebGPU device, and read it
// back. offscreen-export.js stays the page's encoder (WebCodecs; the MP4 file is the kernel's, cc-gpu mp4.rs): it takes the frames in order.
// installs `globalThis.__cozyclayKernelExport` (and `appContext.kernelExport`) for the QA hooks; App.jsx's export menu
// (runShotExport under the page switch) opens its documents here. The sculpt and made card pictures (thumb.rs, drawn
// from export.rs's thumb lists) are `renderSculptThumb` / `renderMadeThumb`, which App.jsx hands to the shelves.
import { physicsOverlaySettings } from "../../physics-overlay-settings.js";

/** The word an exported frame's record carries (export.rs `SIGN`). */
export const SIGN = "kernel-export-cc-gpu";

import { launchValues } from "./launch.js";
// the page's encoder (WebCodecs, a browser library) for App.jsx's export menu and exportVideo below
import { exportOffscreenVideo } from "../../offscreen-export.js";
export { exportOffscreenVideo };
import * as viewportModule from "../viewport/cc_viewport.js";

const WASM = new URL("../viewport/cc_viewport_bg.wasm", import.meta.url);
/** What the export device drew in this page: frames drawn and the last frame's record (the QA hook's `last`). */
const drawn = { frames: 0, last: null };
let loading = null;

// Verification uses the same module and launch look as exports. Loading
// a preview does not acquire a second adapter while the stage is available.
let prepared = null;

export function loadPictureModule(from = null) {
	if (prepared) return prepared;
	prepared = (async () => {
		const module = from ? await import(/* @vite-ignore */ from.href) : viewportModule;
		await module.default({ module_or_path: from ? new URL("cc_viewport_bg.wasm", from) : WASM });
		// the launch look (figure.js), as view-shadow.js hands it to the viewport's session (the same values again when
		// the session has opened): exports and captures draw rig characters in the look the page was launched with
		const launched = JSON.parse(module.call(JSON.stringify({ id: 0, method: "view.launch", params: launchValues() })));
		if (!launched?.ok) console.warn("kernel export: the launch look did not reach the module", launched?.error);
		return module;
	})();
	prepared.catch(() => { prepared = null; });
	return prepared;
}

/** The dedicated export device. Another build can supply its own glue via from. */
export function loadExport(from = null) {
	if (loading) return loading;
	loading = loadPictureModule(from).then(async module => ({ module, device: JSON.parse(await module.export_start()) }));
	loading.catch(() => { loading = null; });
	return loading;
}

/** The page's project document as the project file writes it (JSON text). */
export async function pageDocument(name = "Export") {
	const project = globalThis.__cozyclayProject;
	if (!project?.export) throw new Error("The page has no open project to export");
	const text = await project.export(name, { compact: true });
	return typeof text === "string" ? text : JSON.stringify(text);
}

const asText = (document) => (typeof document === "string" ? document : JSON.stringify(document));

/**
 * Hands the module the page's overlay settings its next picture draws with (export.rs `export_overlays`): the physics
 * overlay (physics-overlay-settings.js; it sits on the shot layer, so exports, captures and pictures of the page show
 * it, posed for the frame they draw) and the active character it rides (cast.js activeChar).
 */
export function sendOverlays(module) {
	module.export_overlays?.(JSON.stringify(pageOverlays()));
}

/** The overlay settings `sendOverlays` hands over (the app's pictures take the same: src/kernel/app-pictures.js). */
export function pageOverlays() {
	return { physics: { ...physicsOverlaySettings() }, active: globalThis.__cozyclay?.activeChar?.id ?? null };
}

/**
 * A document held by the export device for a run of frames: `{ frame(frame, options), range(start, end), close() }`.
 * `frame` answers `{ rgba, width, height, record }`, rows top first (or bottom first with `glRows`, what
 * exportOffscreenVideo's capture answers); `options`: view ("shot" or "timeline"), shotId, width, height, toon.
 */
export async function openExport(document, { from } = {}) {
	const { module, device } = await loadExport(from);
	const handle = module.export_open(asText(document));
	let open = true;
	return {
		device,
		range: (start, end) => JSON.parse(module.export_range(start, end)),
		async frame(frame, { view = "shot", shotId = null, width = 1920, height = 1080, toon = true, glRows = false } = {}) {
			if (!open) throw new Error("The export's document is closed");
			sendOverlays(module);
			const rgba = await module.export_frame(handle, frame, view, shotId, width, height, toon, glRows);
			const record = JSON.parse(module.export_last());
			drawn.last = record;
			drawn.frames += 1;
			return { rgba, width, height, record };
		},
		close() { if (open) { open = false; module.export_close(handle); } },
	};
}

/** One still of `document` (default: the page's) at `frame`: `{ rgba, width, height, record }`, rows top first. */
export async function exportStill({ document = null, frame = 0, ...options } = {}) {
	const held = await openExport(document ?? await pageDocument());
	try { return await held.frame(frame, options); } finally { held.close(); }
}

/**
 * The video of `document` (default: the page's) over the inclusive frame range: every frame drawn by the kernel,
 * encoded by the page (exportOffscreenVideo). Answers exportOffscreenVideo's result.
 */
export async function exportVideo({ document = null, startFrame, endFrame, fps, width = 1920, height = 1080, view = "timeline", shotId = null, toon = true, ...rest } = {}) {
	const held = await openExport(document ?? await pageDocument());
	try {
		// the kernel's normalizeFrameRange (capture.rs): the same words when refused
		const range = held.range(startFrame, endFrame);
		const capture = async (frame) => (await held.frame(frame, { view, shotId, width, height, toon, glRows: true })).rgba;
		return await exportOffscreenVideo({ ...rest, startFrame: range.startFrame, endFrame: range.endFrame, fps, width, height, capture });
	} finally {
		held.close();
	}
}

/** The word a card picture's record carries (thumb.rs `SIGN`). */
export const THUMB_SIGN = "kernel-thumb-cc-gpu";
/** What the card pictures drew in this page: pictures drawn and the last one's record (the QA hook's `thumbs`). */
const thumbs = { drawn: 0, last: null };
let thumbQueue = Promise.resolve();

/** PNG bytes as the data URL `canvas.toDataURL("image/png")` answers. */
function pngDataUrl(bytes) {
	let text = "";
	for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
	return `data:image/png;base64,${btoa(text)}`;
}

/** One card picture drawn by the kernel (thumb.rs `thumb_png`), in turn as the JS renderers queue theirs. */
function cardPicture(kind, input, what) {
	const run = thumbQueue.then(async () => {
		const { module } = await loadExport();
		const bytes = await module.thumb_png(kind, JSON.stringify(input ?? null));
		thumbs.last = JSON.parse(module.thumb_last());
		if (!bytes.length) return null;
		thumbs.drawn += 1;
		return pngDataUrl(bytes);
	});
	thumbQueue = run.catch(() => {});
	return run.catch((error) => {
		console.warn(`[cozyclay] could not draw the ${what} card thumbnail`, error);
		return null;
	});
}

/** sculpt-thumb.js `renderSculptThumb` on the kernel: a PNG data URL of the recipe, or null when it cannot be drawn. */
export const renderSculptThumb = (recipe) => cardPicture("sculpt", recipe, "sculpt");

/** made-thumb.js `renderMadeThumb` on the kernel: a PNG data URL of the card's records, or null (no records, or not drawn). */
export const renderMadeThumb = (records) => cardPicture("made", Array.isArray(records) ? records : [], "made");

// pose-thumbs.js's cache: one picture per model and pose id for the session
const poseThumbs = new Map();

/** pose-thumbs.js `poseThumbnail` on the kernel (pose_thumb.rs): a PNG data URL of the pose on the model's rig, or null. */
export function renderPoseThumb(model, pose) {
	const key = `${model}:${pose.id}`;
	if (!poseThumbs.has(key)) poseThumbs.set(key, cardPicture("pose", { model, pose }, "pose"));
	return poseThumbs.get(key);
}

export function install(ctx) {
	const api = { SIGN, load: loadExport, open: openExport, still: exportStill, video: exportVideo, pageDocument, get last() { return drawn.last; }, get frames() { return drawn.frames; },
		renderSculptThumb, renderMadeThumb, renderPoseThumb, get thumbs() { return { ...thumbs }; } };
	globalThis.__cozyclayKernelExport = api;
	const app = ctx?.appContext ?? null;
	let onApp = false;
	try {
		if (app && Object.isExtensible(app)) { app.kernelExport = api; onApp = true; }
	} catch {
		// a frozen context keeps the global hook only
	}
	return () => {
		if (globalThis.__cozyclayKernelExport === api) delete globalThis.__cozyclayKernelExport;
		if (onApp && app.kernelExport === api) delete app.kernelExport;
	};
}
