// The document, camera and gestures work while the GPU starts. The web renderer also
// supplies on-demand thumbnails when the desktop window owns presentation.
import { gpuLost as viewportDeviceLost } from "./stage-kernel.js";
import { inApp } from "./app-host.js";
import { nativeStage, onStageFailure, seeThrough, showStage } from "./app-stage.js";

export function viewOutput({ kernel, view, painter, opened, recovery, gpuLost = viewportDeviceLost }) {
	let gpu = null, gpuFailed = null, stopped = false, native = false, undoSeeThrough = null;
	const show = () => { if (!stopped && native && opened()) showStage(view); };
	const repaint = () => {
		if (stopped || !opened()) return;
		if (native) show();
		else if (gpu && !lost) void painter.request();
	};
	const stopStage = inApp() ? onStageFailure(reason => {
		native = false;
		undoSeeThrough?.();
		undoSeeThrough = null;
		console.warn("kernel view: the browser resumed drawing the stage", reason);
		repaint();
	}) : null;
	if (stopStage) void nativeStage().then(on => {
		if (!on || stopped) return;
		native = true;
		undoSeeThrough = seeThrough(painter.canvas);
		show();
	});

	let lost = false, starting = false;
	const start = async () => {
		starting = true;
		try {
			gpu = await kernel.startGpu();
			if (stopped) return;
			gpuFailed = null;
			if (lost) recovery()?.restored();
			lost = false;
			repaint();
		} catch (error) {
			gpuFailed = String(error?.message ?? error);
			if (!lost) console.warn("kernel view: the WebGPU device did not start", error);
		} finally {
			starting = false;
		}
	};
	let ready = globalThis.navigator?.gpu ? start() : null;
	if (!ready) gpuFailed = "this page has no WebGPU (navigator.gpu)";
	// A save may arrive before the next device check. Share the restart with
	// pending reads and the watcher so they cannot replace each other's device.
	const ensureReady = () => {
		if (stopped || starting || !(lost || (gpu && gpuLost()))) return ready;
		if (!lost) { lost = true; recovery()?.lost(); }
		ready = start();
		return ready;
	};
	const watch = ready && setInterval(ensureReady, 1000);
	const canPaint = () => !stopped && gpu && !lost && !gpuLost() && opened();
	return {
		repaint, show,
		info: () => ({ gpu, gpuFailed, canvas: painter.info(), ...(native ? { stage: "native" } : {}) }),
		async paint() {
			if (native) return { last: null, failed: null, paints: 0, native: true };
			await ensureReady();
			return canPaint() ? painter.paintNow() : { last: null, failed: gpuFailed ?? "the session is not open", paints: 0 };
		},
		async painted() { await ensureReady(); return painter.idle(); },
		presentNow: () => canPaint() ? painter.presentNow() : false,
		async snapshot() { await ensureReady(); return canPaint() ? kernel.paint(view) : null; },
		remove() {
			stopped = true;
			if (watch) clearInterval(watch);
			stopStage?.();
			if (native) { showStage(view, null); undoSeeThrough?.(); }
			painter.remove();
		},
	};
}
