// Sculpt mode's turntable picture on the kernel view (the picture half of sculpt-stage.jsx's `SculptTurntable` and
// sculpt-part-outline.jsx): while the mode is on, the main pane draws the target alone on the turntable's floor disc
// and ring under its own lights, the clay lump while a run works with no sculpt yet, the parts an edit touched
// glowing, and the selected part's outline. The picture is the kernel's (cc-view scene/sculpt_stage_picture.rs
// through the viewport module's `sculptPicture.*`, cc-viewport sm_picture.rs); this hook hands it the props the
// component took and asks for frames while it animates. The camera is use-sculpt-turntable.js's.
import { useEffect, useRef } from "react";
import { sculptFraming } from "./sculpt-mode.js";
import { objectSize } from "./object-size.js";
import { useUiTheme } from "./theme.js";
import { readChrome } from "./kernel/view-page.js";

const SCULPT_FOV = 35;
const EMPTY_TARGET = { x: 0, y: 0, z: 0, rot: 0 };
const EMPTY_SIZE = { width: 1, height: 1.2, depth: 1 };

/** The panel's selection colour (--select), as sculpt-part-outline.jsx read it. */
function selectColor() {
	try { return getComputedStyle(document.documentElement).getPropertyValue("--select").trim(); } catch { return ""; }
}

/**
 * `sculptMode` on: the turntable picture of `target` (a sculpt object or null) seen from `view` ({ view, nonce }),
 * `busy` (a run works), `selected` (the part selection, { partId, mirrored } or null), `changedParts` ({ nonce, ids }).
 */
export function useSculptPicture({ sculptMode, target, view, busy, selected = null, changedParts = null }) {
	const light = useUiTheme() === "light";
	const framed = sculptFraming(target ?? EMPTY_TARGET, target ? objectSize(target) : EMPTY_SIZE, view?.view, SCULPT_FOV);
	const select = useRef("");
	const selectedKey = selected ? `${selected.partId} ${Boolean(selected.mirrored)}` : "";
	// sculpt-part-outline.jsx reads the colour when the selected ids change
	useEffect(() => { select.current = selectColor(); }, [selectedKey]);
	// the framing radius of the render that mounted the stage: three.js sized the key's shadow box at its first frame
	// (cc-view sculpt_stage_picture.rs shadow_half)
	const mount = useRef(null);
	if (!sculptMode) mount.current = null;
	else if (mount.current === null) mount.current = framed.radius;
	const props = useRef(null);
	props.current = {
		mountRadius: mount.current,
		target: target?.id ?? null, light, busy: Boolean(busy), framing: { target: framed.target, floorY: framed.floorY, radius: framed.radius },
		selected: selected ? { partId: selected.partId, mirrored: Boolean(selected.mirrored) } : null,
		changedParts: changedParts?.nonce ? { nonce: changedParts.nonce, ids: changedParts.ids ?? null } : null,
	};

	useEffect(() => {
		if (!sculptMode) return undefined;
		const state = { raf: 0, kernel: null, sent: null, animating: false };
		// the chrome DualRender centres the main pane's picture away from (viewport-visible-rect.js), read each frame
		const canvasRect = () => { const r = document.querySelector("canvas[data-kernel-view]")?.getBoundingClientRect(); return r ? [r.x, r.y, r.width, r.height] : null; };
		const now = () => ({ ...props.current, selectColor: select.current, chrome: { ...readChrome(), canvas: canvasRect() } });
		const call = (method, params) => state.kernel.kernel.view(method, { view: state.kernel.name, ...params });
		const frame = () => {
			try {
				const kernel = globalThis.__cozyclayKernelView;
				if (kernel?.kernel && kernel !== state.kernel) {
					state.kernel = kernel;
					state.sent = JSON.stringify(now());
					state.animating = Boolean(call("sculptPicture.open", { ...now(), now: performance.now() })?.animating);
					kernel.repaint?.();
				} else if (state.kernel) {
					const sent = JSON.stringify(now());
					if (sent !== state.sent || state.animating) {
						state.sent = sent;
						state.animating = Boolean(call("sculptPicture.sync", { ...now(), now: performance.now() })?.animating);
						state.kernel.repaint?.();
					}
				}
			} catch (error) {
				console.warn("sculpt picture: the kernel did not answer", error);
			}
			state.raf = requestAnimationFrame(frame);
		};
		state.raf = requestAnimationFrame(frame);
		globalThis.__cozyclaySculptPicture = { state: () => (state.kernel ? call("sculptPicture.state", {}) : null) };
		return () => {
			cancelAnimationFrame(state.raf);
			delete globalThis.__cozyclaySculptPicture;
			if (!state.kernel) return;
			try { call("sculptPicture.close", {}); } catch { /* the module went with the page */ }
			globalThis.__cozyclayKernelView?.repaint?.();
		};
	}, [sculptMode]);
}
