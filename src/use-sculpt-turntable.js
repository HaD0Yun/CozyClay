// Sculpt mode's turntable camera on the kernel view (lane page-modes): while the mode is on, the main pane shows the
// turntable's own camera in place of the editor camera, its orbit takes the viewport's pointer and wheel (left turns,
// middle dollies, right pans; the editor's fly navigation is off), it turns slowly while a run works until the
// operator's first grab, and it is put back on the sculpt when the target, a view button (W/E/R) or the sculpt's size
// step changes. Leaving the mode gives the editor camera back as it was. The camera, the orbit and the grab are the
// kernel's (cc-view camera/sculpt_turntable.rs through bind/camera.js `sculptTurntable`); this hook is
// sculpt-stage.jsx's `SculptTurntable` without the three.js scene.
import { useEffect, useRef } from "react";
import { sculptFraming } from "./sculpt-mode.js";
import { objectSize } from "./object-size.js";
import { sculptTurntable } from "./kernel/bind/camera.js";

const SCULPT_FOV = 35;
// Where a new sculpt lands (object.sculpt without placement): the origin.
const EMPTY_TARGET = { x: 0, y: 0, z: 0, rot: 0 };
const EMPTY_SIZE = { width: 1, height: 1.2, depth: 1 };

const rectOf = (selector) => {
	const r = document.querySelector(selector)?.getBoundingClientRect();
	return r ? [r.left, r.top, r.width, r.height] : null;
};

/** The orbit input of a canvas event (OrbitControls reads the button, the client position and Ctrl/Meta/Shift). */
function orbitEvent(event) {
	switch (event.type) {
		case "pointerdown":
		case "pointermove":
		case "pointerup":
		case "pointercancel":
			if (event.pointerType === "touch") return null;
			return { type: event.type, pointerId: event.pointerId, button: event.button, clientX: event.clientX, clientY: event.clientY, modified: Boolean(event.ctrlKey || event.metaKey || event.shiftKey) };
		case "wheel":
			return { type: "wheel", deltaY: event.deltaY, clientX: event.clientX, clientY: event.clientY };
		default:
			return null;
	}
}

/** `sculptMode` on: the turntable on `target` (a sculpt object or null), `view` ({ view, nonce }), `busy` (a run works). */
export function useSculptTurntable({ sculptMode, target, view, busy }) {
	const props = useRef({ target, view, busy });
	props.current = { target, view, busy };
	const open = useRef(null);
	const sceneCamera = useRef(null);
	const size = target ? objectSize(target) : EMPTY_SIZE;
	const sizeStep = Math.round((size?.height ?? 0) * 4);

	const place = () => {
		const { target: t, view: v } = props.current;
		const framing = sculptFraming(t ?? EMPTY_TARGET, t ? objectSize(t) : EMPTY_SIZE, v?.view, SCULPT_FOV);
		sculptTurntable("place", { id: open.current?.id, position: framing.position, target: framing.target });
	};

	useEffect(() => {
		if (!sculptMode) return undefined;
		const state = { id: `sculpt-${Math.random().toString(36).slice(2)}`, opened: false, raf: 0 };
		open.current = state;
		const divert = (event) => {
			const input = orbitEvent(event);
			if (!input) return null;
			try {
				const answer = sculptTurntable("input", { id: state.id, event: input });
				if (answer?.events?.includes("change")) globalThis.__cozyclayKernelView?.repaint?.();
			} catch (error) { console.warn("sculpt turntable: an input did not reach the kernel", error); }
			return { navigating: false };
		};
		const frame = () => {
			const kernel = globalThis.__cozyclayKernelView;
			try {
				if (!state.opened && kernel) {
					const canvas = document.querySelector("canvas[data-kernel-view]");
					const pane = rectOf(".vp-pane.vp-main");
					const editor = kernel.camera("editor");
					const opened = sculptTurntable("open", { id: state.id, clientHeight: canvas?.clientHeight ?? 1, aspect: pane ? pane[2] / pane[3] : 1, busy: Boolean(props.current.busy) });
					if (opened) {
						sceneCamera.current = editor;
						state.opened = true;
						kernel.setMode?.({ divert, navigation: false });
						place();
						kernel.repaint?.();
					}
				}
				if (state.opened) {
					// the canvas draws on demand (sculpt-stage.jsx invalidated on a change, or every frame while it spins):
					// a frame that moved the camera or changed its lens asks for a picture
					const now = sculptTurntable("frame", { id: state.id, pane: rectOf(".vp-pane.vp-main") ?? [0, 0, 0, 0], dock: rectOf(".bottom-window") });
					const key = JSON.stringify([now?.camera?.position, now?.camera?.quaternion, now?.camera?.projection]);
					if (key !== state.shown) { state.shown = key; kernel?.repaint?.(); }
				}
			} catch (error) {
				console.warn("sculpt turntable: the kernel did not answer", error);
			}
			state.raf = requestAnimationFrame(frame);
		};
		state.raf = requestAnimationFrame(frame);
		return () => {
			cancelAnimationFrame(state.raf);
			open.current = null;
			sceneCamera.current = null;
			if (!state.opened) return;
			try { sculptTurntable("close", { id: state.id }); } catch { /* the module went with the page */ }
			const kernel = globalThis.__cozyclayKernelView;
			kernel?.setMode?.({});
			kernel?.repaint?.();
		};
	}, [sculptMode]);

	// Refit on a new target, a view button, or a sculpt that grew or shrank by a step while a run lands; an orbit in
	// between is the operator's own.
	useEffect(() => {
		if (sculptMode && open.current?.opened) place();
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [sculptMode, target?.id, view?.nonce, sizeStep]);

	useEffect(() => {
		if (sculptMode && open.current?.opened) sculptTurntable("busy", { id: open.current.id, busy: Boolean(busy) });
	}, [sculptMode, busy]);
	return sceneCamera;
}
