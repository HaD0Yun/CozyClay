// The Studio viewport's session in Rust (cc-view, through WASM) beside the three.js viewport, under the page switch
// COZYCLAY_KERNEL_VIEW=1. It is opened from what the page shows (the viewport's setup and state, in the screen
// oracle's shapes), takes every pointer, wheel and key event the window gets in the capture phase, before the page's
// own listeners, and the playhead's moves, and answers its own state and draw (window.__cozyclayKernelView), so the two
// viewports can be compared on the same gestures. The session's picture is drawn by the kernel's renderer (cc-gpu on
// WebGPU) into a canvas over the main pane (view-canvas.js), repainted after every change it takes. The session opens
// by itself once the page's project is up (view-page.js), or when a tool calls `open`. Pose and IK editing, the shot
// inset and the pickers the page's own panels use stay on three.js.
import { loadViewWasm } from "./view-wasm.js";
import { frameEvent, viewEvent } from "./view-events.js";
import { kernelCanvas } from "./view-canvas.js";
import { pageReady, readDoc, readSetup, readState } from "./view-page.js";

const DOM_EVENTS = ["pointerdown", "pointermove", "pointerup", "wheel", "keydown", "keyup"];
let installs = 0;

/**
 * Installs the session's listeners and its QA hook. `frameNow()` reads the page's playhead. Answers the uninstall.
 * The session opens when `open(setup, state)` is called (the hook; the page or a tool reads both from the page).
 */
export async function installKernelView({ frameNow = () => globalThis.__cozyclay?.tlFrame ?? 0, view = `main-${++installs}`, target = globalThis, appContext = null } = {}) {
	const kernel = await loadViewWasm();
	let opened = false, frame = null, last = null, inputs = 0, failed = null, moves = [], told = false, autoOpening = false;
	// the kernel's renderer on the browser's WebGPU device, and its canvas over the main pane
	let gpu = null, gpuFailed = null, painter = null;
	if (globalThis.document && globalThis.navigator?.gpu) {
		try { gpu = await kernel.startGpu(); painter = kernelCanvas({ kernel, view }); }
		catch (error) { gpuFailed = String(error?.message ?? error); console.warn("kernel view: the WebGPU device did not start; the three.js canvas stays in view", error); }
	} else gpuFailed = "this page has no WebGPU (navigator.gpu)";
	const repaint = () => { if (opened && painter) void painter.request(); };
	const send = events => {
		if (!opened || !events.length) return;
		try { last = kernel.view("view.input", { view, events }); inputs += events.length; moves.push(...last.moves); repaint(); }
		catch (error) { failed = String(error?.message ?? error); console.warn("kernel view: an input did not reach the session", error); }
	};
	// opens on the page by itself once its project is up, unless a tool opened it first
	const autoOpen = async () => {
		if (opened || told || autoOpening || !globalThis.document || !pageReady()) return;
		autoOpening = true;
		try { const state = await readState(); if (!told) hook.open(readSetup(), state, { auto: true }); }
		catch (error) { failed = String(error?.message ?? error); }
		finally { autoOpening = false; }
	};
	// the playhead first: an event is made at the frame the page shows
	const playhead = () => {
		const now = frameNow();
		if (!opened || now === frame || !Number.isFinite(now)) return [];
		frame = now;
		return [frameEvent(now)];
	};
	const listener = event => {
		const shaped = viewEvent(event);
		send([...playhead(), ...(shaped ? [shaped] : [])]);
	};
	for (const type of DOM_EVENTS) target.addEventListener?.(type, listener, { capture: true, passive: true });
	let raf = 0;
	// a document the page loaded (another project, a file opened): the session takes the document as the page holds
	// it now. Commits, undo and redo are left to the session: the viewport's own gestures and keys make them, and the
	// session made the same edit itself (a panel's commit is not taken yet: PORT-page.md, not done)
	let reading = null;
	const stopSettled = appContext?.onDocumentSettled?.(kind => {
		if (kind !== "load" || !opened || !globalThis.document || !pageReady()) return;
		reading = (reading ?? Promise.resolve()).then(() => readDoc()).then(doc => { hook.doc(doc); }, error => { failed = String(error?.message ?? error); }).finally(() => { reading = null; });
	}) ?? null;
	const tick = () => { void autoOpen(); send(playhead()); raf = globalThis.requestAnimationFrame?.(tick) ?? 0; };
	raf = globalThis.requestAnimationFrame?.(tick) ?? 0;
	const hook = globalThis.__cozyclayKernelView = {
		/** Opens (or opens again) the session on what the page shows now. */
		open(setup, state, { auto = false } = {}) {
			if (!auto) told = true;
			const answer = kernel.view("view.open", { view, setup, state });
			opened = true; frame = state?.frame ?? frameNow(); last = { state: answer.state, moves: [] }; failed = null; moves = [];
			repaint();
			return answer.state;
		},
		/** The session's state now (the oracle's state shape). */
		state: () => (opened ? kernel.view("view.state", { view }).state : null),
		/** The editor camera after each in-drag move since the last call (the oracle's `moves` of a step). */
		takeMoves: () => moves.splice(0),
		/** The draw at the playhead (the oracle's draw shape). */
		draw: () => (opened ? kernel.view("view.draw", { view }) : null),
		/** The page's stores changed outside the viewport: the session takes the document as it is now. */
		doc: doc => { if (!opened) return null; const state = kernel.view("view.doc", { view, doc }).state; repaint(); return state; },
		/** Paints the session now with the kernel's renderer; answers the paint's record (sign, size, report) or the failure. */
		paint: async () => (painter && opened ? painter.paintNow() : { last: null, failed: gpuFailed ?? "the session is not open", paints: 0 }),
		/** Resolves when no paint is in flight. */
		painted: () => painter?.idle() ?? Promise.resolve(),
		info: () => ({ opened, inputs, frame, failed, gpu, gpuFailed, canvas: painter?.info() ?? null }),
		kernel,
	};
	return () => {
		for (const type of DOM_EVENTS) target.removeEventListener?.(type, listener, { capture: true });
		if (raf) globalThis.cancelAnimationFrame?.(raf);
		painter?.remove();
		stopSettled?.();
		try { if (opened) kernel.view("view.close", { view }); } catch { /* the module went with the page */ }
		if (globalThis.__cozyclayKernelView === hook) delete globalThis.__cozyclayKernelView;
	};
}
