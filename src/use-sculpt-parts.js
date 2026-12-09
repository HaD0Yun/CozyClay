// Sculpt mode's part pick and part gizmo on the kernel view: a still left click on the turntable picks the part under
// it (on empty space it clears, unless the press was on a gizmo handle), and the selected part's gizmo (W move, E
// rotate, R scale; Shift scales evenly) drags the part; the drag's release writes one object.sculpt edit through the
// panel's `parts.commit` (one undo), and a refused edit puts the part back. The pick, the gizmo's handles and its
// arithmetic are the kernel's (cc-viewport sm_parts.rs, the viewport module's `sculptParts.*`); this hook is
// sculpt-stage.jsx's part pick and sculpt-part-gizmo.jsx without the three.js scene. The canvas's pointer events
// reach the parts before the turntable's orbit (a capture listener): a press on a handle, and the moves and the wheel
// while the gizmo has the orbit off, do not reach the orbit, as the gizmo's `orbit.enabled = false` did.
import { useEffect, useRef } from "react";

const POINTER = ["pointerdown", "pointermove", "wheel"];

const rectOf = (selector) => {
	const r = document.querySelector(selector)?.getBoundingClientRect();
	return r ? [r.left, r.top, r.width, r.height] : null;
};

/** The chrome dualview.jsx's updateVisibleViewOffsets reads (the main pane's camera is its editor slot in Sculpt mode). */
const chromeOf = () => ({ leftColumn: rectOf(".studio-left-column"), rightColumn: rectOf(".studio-right-column"), topbar: rectOf(".topbar"), dock: rectOf(".studio-dock-slot") });

/** `sculptMode` on: the part pick and gizmo on `target` (a sculpt object or null) with `parts` (the panel's selection, tool, commit). */
export function useSculptParts({ sculptMode, target, parts }) {
	const live = useRef({ parts });
	live.current = { parts };
	const open = useRef(null);
	/** One `sculptParts.*` call on the viewport's session; null when the parts are not open there. */
	const call = (method, params = {}) => {
		const kernel = globalThis.__cozyclayKernelView;
		if (!kernel?.kernel || !open.current?.opened) return null;
		try { return kernel.kernel.view(method, { view: kernel.name, ...params }); }
		catch (error) { console.warn(`sculpt parts: ${method} did not reach the kernel`, error); return null; }
	};

	useEffect(() => {
		if (!sculptMode) return undefined;
		const state = { opened: false, raf: 0, shift: false, canvas: null, shown: "" };
		open.current = state;
		const shiftOf = (event) => { state.shift = Boolean(event.shiftKey); };
		const onEvent = (event) => {
			if (!state.opened) return;
			const canvas = state.canvas;
			const shaped = { type: event.type, button: event.button ?? 0, clientX: event.clientX, clientY: event.clientY, pointerType: event.pointerType ?? "mouse", onCanvas: event.target === canvas };
			const answer = call("sculptParts.event", { event: shaped, pane: rectOf(".vp-pane.vp-main") ?? [0, 0, 0, 0], shift: state.shift, chrome: chromeOf() });
			if (!answer) return;
			const kernel = globalThis.__cozyclayKernelView;
			// TransformControls' onPointerDown captured the pointer
			if (event.type === "pointerdown" && answer.capture && !document.pointerLockElement) { try { canvas?.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ } }
			if (answer.edit) {
				let ok = false;
				try { ok = Boolean(live.current.parts?.commit?.(answer.edit)); } catch (error) { console.warn("sculpt parts: the part edit was not committed", error); }
				call("sculptParts.committed", { ok });
			}
			if (answer.select !== undefined) live.current.parts?.onSelect?.(answer.select);
			const shown = JSON.stringify([answer.stage?.axis, answer.stage?.dragging, answer.stage?.previewing]);
			if (shown !== state.shown || answer.stage?.dragging || answer.edit) { state.shown = shown; kernel?.repaint?.(); }
			// the orbit is off: the event stops here (the turntable's orbit never sees it)
			if (answer.orbit === false && event.type !== "pointerup") {
				if (event.type === "wheel") event.preventDefault();
				event.stopImmediatePropagation();
			}
		};
		const attach = (canvas) => {
			state.canvas = canvas;
			for (const type of POINTER) canvas.addEventListener(type, onEvent, { capture: true, passive: false });
		};
		window.addEventListener("pointerup", onEvent, true);
		window.addEventListener("pointermove", shiftOf, true);
		window.addEventListener("keydown", shiftOf, true);
		window.addEventListener("keyup", shiftOf, true);
		const frame = () => {
			const kernel = globalThis.__cozyclayKernelView;
			const canvas = document.querySelector("canvas[data-kernel-view]");
			if (!state.opened && kernel?.kernel && kernel.info?.().opened && canvas) {
				state.opened = true;
				attach(canvas);
				const p = live.current.parts;
				const answer = call("sculptParts.open", { target: open.current?.target?.id ?? null, recipe: open.current?.target?.recipe ?? null, selected: p?.selected ?? null, tool: p?.tool ?? "move", chrome: chromeOf() });
				globalThis.__cozyclaySculptParts = { sign: answer?.sign ?? null, state: () => call("sculptParts.state") };
				kernel.repaint?.();
			}
			if (!state.opened) state.raf = requestAnimationFrame(frame);
		};
		state.target = target;
		state.raf = requestAnimationFrame(frame);
		return () => {
			cancelAnimationFrame(state.raf);
			if (state.canvas) for (const type of POINTER) state.canvas.removeEventListener(type, onEvent, { capture: true });
			window.removeEventListener("pointerup", onEvent, true);
			window.removeEventListener("pointermove", shiftOf, true);
			window.removeEventListener("keydown", shiftOf, true);
			window.removeEventListener("keyup", shiftOf, true);
			call("sculptParts.close");
			open.current = null;
			delete globalThis.__cozyclaySculptParts;
			globalThis.__cozyclayKernelView?.repaint?.();
		};
	}, [sculptMode]); // eslint-disable-line react-hooks/exhaustive-deps

	// The components' props: a new recipe or selection is a new gizmo frame (the held write ends, the controls attach
	// or detach); the tool is the gizmo's mode.
	const recipe = target?.recipe ?? null, selected = parts?.selected ?? null;
	if (open.current) open.current.target = target;
	useEffect(() => {
		if (!sculptMode || !open.current?.opened) return;
		call("sculptParts.sync", { target: target?.id ?? null, recipe, selected });
		globalThis.__cozyclayKernelView?.repaint?.();
	}, [sculptMode, target?.id, recipe, selected]); // eslint-disable-line react-hooks/exhaustive-deps
	useEffect(() => {
		if (!sculptMode || !open.current?.opened) return;
		call("sculptParts.sync", { tool: parts?.tool ?? "move" });
		globalThis.__cozyclayKernelView?.repaint?.();
	}, [sculptMode, parts?.tool]); // eslint-disable-line react-hooks/exhaustive-deps
}
