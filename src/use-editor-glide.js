import { useCallback, useEffect, useRef } from "react";
import { aimAt, placeEditorCamera } from "./kernel/camera-kernel.js";

// Animate panel framing on the free eye. A new gesture takes control immediately.
export function useEditorGlide() {
	const pending = useRef(0);
	const cancel = useCallback(() => {
		if (pending.current) cancelAnimationFrame(pending.current);
		pending.current = 0;
	}, []);
	useEffect(() => {
		const events = ["pointerdown", "keydown", "wheel", "blur"];
		for (const name of events) window.addEventListener(name, cancel, true);
		return () => {
			cancel();
			for (const name of events) window.removeEventListener(name, cancel, true);
		};
	}, [cancel]);

	return useCallback(({ position, target }) => {
		cancel();
		const view = globalThis.__cozyclayKernelView;
		const eye = view?.camera("editor");
		if (!eye) return;
		const start = performance.now(), end = position ?? eye.position;
		const { yaw, pitch } = aimAt(end, target);
		const delta = yaw - eye.rotation.y;
		const turn = Math.atan2(Math.sin(delta), Math.cos(delta));
		const step = now => {
			pending.current = 0;
			if (globalThis.__cozyclayKernelView !== view || view.lockState().held) return;
			const t = Math.min(1, Math.max(0, (now - start) / 320));
			const ease = t * t * (3 - 2 * t);
			const at = axis => eye.position[axis] + (end[axis] - eye.position[axis]) * ease;
			placeEditorCamera({
				position: { x: at("x"), y: at("y"), z: at("z") },
				yaw: eye.rotation.y + turn * ease,
				pitch: eye.rotation.x + (pitch - eye.rotation.x) * ease,
			});
			if (t < 1) pending.current = requestAnimationFrame(step);
		};
		pending.current = requestAnimationFrame(step);
	}, [cancel]);
}
