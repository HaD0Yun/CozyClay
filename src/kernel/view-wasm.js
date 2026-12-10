// The viewport's module in the page (native/kernel crate cc-viewport, built into ./viewport/): cc-view's session
// methods (`view.*`, page/surface.rs) and the session drawn by the kernel's renderer (cc-gpu) on the browser's WebGPU
// device. It is instantiated on its own beside the document kernel (kernel-wasm.js), so the viewport's session never
// shares memory or state with the document's owner. Loaded by the viewport's session
// (view-shadow.js). Node (tools) reads the module from disk; there the GPU is not started and only `view.*` answers.
import init, { initSync, call as moduleCall, paint as modulePaint, present as modulePresent, attach_canvas as moduleAttachCanvas, detach_canvas as moduleDetachCanvas, start_gpu as moduleStartGpu, last_paint as moduleLastPaint, asset_model as moduleAssetModel, asset_model_image as moduleAssetModelImage, asset_texels as moduleAssetTexels, asset_forget as moduleAssetForget, asset_report as moduleAssetReport, trace_rgba as moduleTraceRgba, mux_mp4 as moduleMuxMp4, annotate_view as moduleAnnotateView } from "./viewport/cc_viewport.js";
import { inApp } from "./app-host.js";
import { forwardAsset, forwardCall, nativeStage } from "./app-stage.js";

const url = new URL("./viewport/cc_viewport_bg.wasm", import.meta.url);
let loading = null;

/** Imports for every function a plain module asks for, each throwing when called (a module built without bindings). */
export function stubImports(module) {
	const imports = {};
	for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
		if (kind !== "function") throw new Error(`the viewport module asks for a ${kind} import (${from}.${name})`);
		(imports[from] ??= {})[name] = () => { throw new Error(`the viewport module called ${from}.${name}, which the page does not give`); };
	}
	return imports;
}

/** `{ call, view }` over a request function that takes and answers JSON text. */
function surfaceOver(callText) {
	let sequence = 0;
	/** One request object -> one response object ({ id, ok, result } or { id, ok: false, error }). */
	const call = request => JSON.parse(callText(JSON.stringify({ id: ++sequence, ...request })));
	/** A `view.*` method's result, or a thrown Error with the module's code and message. */
	function view(method, params = {}) {
		const response = call({ method, params });
		if (response?.ok) return response.result;
		throw Object.assign(new Error(response?.error?.message ?? "the viewport session gave no answer"), { code: response?.error?.code ?? "KERNEL" });
	}
	return { call, view };
}

/** A plain C-ABI module (the scene kernel's cc_alloc / cc_handle / cc_free envelope) as `{ call, view }`. */
export async function viewModule(bytes) {
	const module = await WebAssembly.compile(bytes);
	const instance = await WebAssembly.instantiate(module, stubImports(module));
	const exports = instance.exports;
	const encoder = new TextEncoder(), decoder = new TextDecoder();
	return surfaceOver(text => {
		const bytesIn = encoder.encode(text);
		const ptr = exports.cc_alloc(bytesIn.length);
		new Uint8Array(exports.memory.buffer, ptr, bytesIn.length).set(bytesIn);
		const out = exports.cc_handle(ptr, bytesIn.length);
		exports.cc_free(ptr, bytesIn.length);
		const view = new DataView(exports.memory.buffer), length = view.getUint32(out, true);
		return decoder.decode(new Uint8Array(exports.memory.buffer, out + 4, length));
	});
}

/**
 * The viewport module, loaded once: `{ call, view, startGpu, paint, attach, present, detach, assets }`. `startGpu()` opens
 * the WebGPU device (answers what it is); `paint(view)` draws the session and reads it back: `{ rgba, width, height,
 * sign, report, skipped }`; `attach(view, canvas)` takes a canvas's WebGPU context as the session's stage and
 * `present(view, x, y)` draws the session into it, the main pane's picture's top left corner at (x, y) of the canvas's
 * drawing buffer, nothing read back: answers the paint's record (`paint`'s without `rgba`).
 */
export function loadViewWasm(from = url) {
	if (loading) return loading;
	const fs = globalThis.process?.getBuiltinModule?.("node:fs");
	// inside the app, every request and stored file also goes to the app's native stage (app-stage.js), in order; it
	// drops them when the app does not draw the stage. In a browser tab the module is called as it is.
	const app = inApp();
	if (app) void nativeStage();
	const callText = app ? text => { const out = moduleCall(text); forwardCall(text); return out; } : moduleCall;
	loading = (fs && from.protocol === "file:" ? Promise.resolve(initSync({ module: fs.readFileSync(from) })) : init({ module_or_path: from })).then(() => ({
		...surfaceOver(callText),
		startGpu: async () => JSON.parse(await moduleStartGpu()),
		paint: async view => {
			const rgba = await modulePaint(view);
			return { rgba, ...JSON.parse(moduleLastPaint()) };
		},
		attach: (view, canvas) => JSON.parse(moduleAttachCanvas(view, canvas)),
		present: (view, x, y, canvas) => JSON.parse(modulePresent(view, x, y, canvas.width, canvas.height)),
		detach: view => moduleDetachCanvas(view),
		// the stored files the scene shows (sh-assets.js): model bytes, decoded pictures, what the module holds
		assets: {
			model: (id, type, bytes) => { if (app) forwardAsset("model", { id, kind: type }, bytes); return JSON.parse(moduleAssetModel(id, type, bytes)); },
			modelImage: (id, index) => moduleAssetModelImage(id, index),
			texels: (id, image, width, height, rgba) => { if (app) forwardAsset("texels", { id, image, width, height }, rgba); return moduleAssetTexels(id, image, width, height, rgba); },
			forget: id => { if (app) forwardAsset("forget", { id }); return moduleAssetForget(id); },
			report: () => JSON.parse(moduleAssetReport()),
		},
		// verify_result's trace plot and the export's MP4 file (tr_assets.rs, studio-kernel.js)
		trace: request => moduleTraceRgba(request),
		mux: (meta, data, description) => moduleMuxMp4(meta, data, description),
		// the annotated picture of the view (annotate.rs): { rgba, width, height }, rows top first
		annotate: (rgba, width, height, request) => {
			const out = moduleAnnotateView(rgba, width, height, JSON.stringify(request)), head = new DataView(out.buffer, out.byteOffset, 8);
			return { rgba: out.subarray(8), width: head.getUint32(0, true), height: head.getUint32(4, true) };
		},
	}));
	loading.catch(() => { loading = null; });
	return loading;
}
