// Bind slot "export" (index.js, native/kernel/PORT-BIND.md). Owner: lane bind-export.
// The final picture and video drawn by the kernel's renderer in the page: the viewport module's export entry points
// (crate cc-viewport, export.rs) draw each frame of the page's project document through the picture chain (the same
// list the kernel's video draws: picture.rs, with the text cards' lettering) on the page's WebGPU device, and read it
// back. offscreen-export.js stays the page's encoder (WebCodecs and the MP4 muxer): it takes the frames in order.
// installs `globalThis.__cozyclayKernelExport` (and `appContext.kernelExport`) for the export menu and the QA hooks;
// App.jsx's export menu does not call it yet: routing it there under the page switch is the join's line (App.jsx is
// bind-input's). The sculpt and made card pictures (export.rs thumb_list) have no page entry point yet.
/** The word an exported frame's record carries (export.rs `SIGN`). */
export const SIGN = "kernel-export-cc-gpu";

const MODULE = new URL("../viewport/cc_viewport.js", import.meta.url);
let loading = null;

/**
 * The viewport module with its export device started, loaded once: `{ module, device }`. The module is the one the
 * viewport loads (view-wasm.js); its export entry points keep their own WebGPU device. `from`: the module's glue.
 */
export function loadExport(from = MODULE) {
	if (loading) return loading;
	loading = (async () => {
		const module = await import(/* @vite-ignore */ from.href);
		await module.default({ module_or_path: new URL("cc_viewport_bg.wasm", from) });
		const device = JSON.parse(await module.export_start());
		return { module, device };
	})();
	loading.catch(() => { loading = null; });
	return loading;
}

/** The page's project document as the project file writes it (JSON text). */
export async function pageDocument(name = "Export") {
	const project = globalThis.__cozyclayProject;
	if (!project?.export) throw new Error("The page has no open project to export");
	const text = await project.export(name);
	return typeof text === "string" ? text : JSON.stringify(text);
}

const asText = (document) => (typeof document === "string" ? document : JSON.stringify(document));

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
			const rgba = await module.export_frame(handle, frame, view, shotId, width, height, toon, glRows);
			return { rgba, width, height, record: JSON.parse(module.export_last()) };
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
		const { exportOffscreenVideo } = await import("../../offscreen-export.js");
		const capture = async (frame) => (await held.frame(frame, { view, shotId, width, height, toon, glRows: true })).rgba;
		return await exportOffscreenVideo({ ...rest, startFrame: range.startFrame, endFrame: range.endFrame, fps, width, height, capture });
	} finally {
		held.close();
	}
}

export function install(ctx) {
	const api = { SIGN, load: loadExport, open: openExport, still: exportStill, video: exportVideo, pageDocument };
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
