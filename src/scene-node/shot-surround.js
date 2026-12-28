import { PerspectiveCamera } from "three";
import { fitAspect } from "../shot-frame.js";

// Extend the shot's image plane out to the edges of the visible stage. Keep
// the recording camera intact for picking, guides, filmstrip and export.
export function createShotSurround() {
	const view = new PerspectiveCamera();
	let lastFrame;
	return function draw(surround, render, shot, pane, rectOf, ink) {
		const stage = rectOf(surround);
		const gate = fitAspect(pane, shot.aspect);
		if (Math.min(stage.w, stage.h, gate.w, gate.h) <= 0) return;
		const left = gate.x - stage.x, top = gate.y - stage.y;
		const frame = surround.firstElementChild;
		const bounds = [left, top, gate.w, gate.h];
		if (frame !== lastFrame?.element || bounds.some((v, i) => v !== lastFrame.bounds[i])) {
			Object.assign(frame.style, { left: left + "px", top: top + "px", width: gate.w + "px", height: gate.h + "px" });
			lastFrame = { element: frame, bounds };
		}

		// Optical shifts are fractions of the output, including for portrait
		// gates. Express them in the gate's pixels before widening the frustum.
		const shift = shot.view?.enabled ? shot.view : null;
		const dx = shift ? shift.offsetX * gate.w / shift.fullWidth : 0;
		const dy = shift ? shift.offsetY * gate.h / shift.fullHeight : 0;
		view.copy(shot, false);
		view.setViewOffset(gate.w, gate.h, dx - left, dy - top, stage.w, stage.h);
		render(view, stage, null, ink);
	};
}
