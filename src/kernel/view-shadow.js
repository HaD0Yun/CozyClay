// The Studio viewport's session in Rust (cc-view, through WASM) beside the three.js viewport, under the page switch
// COZYCLAY_KERNEL_VIEW=1. It is opened from what the page shows (the viewport's setup and state, in the screen
// oracle's shapes), takes every pointer, wheel and key event the window gets in the capture phase, before the page's
// own listeners, and the playhead's moves, and answers its own state and draw (window.__cozyclayKernelView), so the two
// viewports can be compared on the same gestures. The canvas the user sees is still the three.js one: the kernel's
// renderer (the picture group's) is bound to the canvas when it lands. Pose and IK editing stay on three.js.
import { loadViewWasm } from "./view-wasm.js";
import { frameEvent, viewEvent } from "./view-events.js";

const DOM_EVENTS = ["pointerdown", "pointermove", "pointerup", "wheel", "keydown", "keyup"];
let installs = 0;

/**
 * Installs the session's listeners and its QA hook. `frameNow()` reads the page's playhead. Answers the uninstall.
 * The session opens when `open(setup, state)` is called (the hook; the page or a tool reads both from the page).
 */
export async function installKernelView({ frameNow = () => globalThis.__cozyclay?.tlFrame ?? 0, view = `main-${++installs}`, target = globalThis } = {}) {
	const kernel = await loadViewWasm();
	let opened = false, frame = null, last = null, inputs = 0, failed = null, moves = [];
	const send = events => {
		if (!opened || !events.length) return;
		try { last = kernel.view("view.input", { view, events }); inputs += events.length; moves.push(...last.moves); }
		catch (error) { failed = String(error?.message ?? error); console.warn("kernel view: an input did not reach the session", error); }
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
	const tick = () => { send(playhead()); raf = globalThis.requestAnimationFrame?.(tick) ?? 0; };
	raf = globalThis.requestAnimationFrame?.(tick) ?? 0;
	const hook = globalThis.__cozyclayKernelView = {
		/** Opens (or opens again) the session on what the page shows now. */
		open(setup, state) {
			const answer = kernel.view("view.open", { view, setup, state });
			opened = true; frame = state?.frame ?? frameNow(); last = { state: answer.state, moves: [] }; failed = null; moves = [];
			return answer.state;
		},
		/** The session's state now (the oracle's state shape). */
		state: () => (opened ? kernel.view("view.state", { view }).state : null),
		/** The editor camera after each in-drag move since the last call (the oracle's `moves` of a step). */
		takeMoves: () => moves.splice(0),
		/** The draw at the playhead (the oracle's draw shape). */
		draw: () => (opened ? kernel.view("view.draw", { view }) : null),
		/** The page's stores changed outside the viewport: the session takes the document as it is now. */
		doc: doc => (opened ? kernel.view("view.doc", { view, doc }).state : null),
		info: () => ({ opened, inputs, frame, failed }),
		kernel,
	};
	return () => {
		for (const type of DOM_EVENTS) target.removeEventListener?.(type, listener, { capture: true });
		if (raf) globalThis.cancelAnimationFrame?.(raf);
		try { if (opened) kernel.view("view.close", { view }); } catch { /* the module went with the page */ }
		if (globalThis.__cozyclayKernelView === hook) delete globalThis.__cozyclayKernelView;
	};
}
