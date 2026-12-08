// The viewport canvas drawn by the kernel (page switch COZYCLAY_KERNEL_VIEW=1): the page's one viewport canvas, in
// the stage where the three.js canvas stood (App.jsx's host element), the same size (the stage's box, its drawing
// buffer that box times the device pixel ratio, as the three.js canvas had it), marked `data-engine` as that canvas
// was, so the page's hooks and tools find it the same way. It takes the pointer (view-shadow.js listens on it). It
// shows the Rust session's picture (cc-viewport: cc-view's draw, cc-gpu on WebGPU) in the main pane's rectangle.

/**
 * A painter for the session `view` of `kernel` (view-wasm.js) in `host`: `request()` asks for a paint (one at a
 * time, the last request wins), `paintNow()` paints and answers the paint's record, `fit()` sizes the drawing buffer
 * to the canvas box (answers whether it changed), `remove()` takes the canvas away.
 */
export function kernelCanvas({ kernel, view, host }) {
	const canvas = document.createElement("canvas");
	canvas.dataset.engine = "cc-viewport";
	canvas.dataset.kernelView = "1";
	// the three.js canvas's own box (react-three-fiber: a block that fills its container)
	Object.assign(canvas.style, { display: "block", width: "100%", height: "100%", touchAction: "none" });
	host.appendChild(canvas);
	const context = canvas.getContext("2d");
	let painting = null, wanted = false, last = null, failed = null, paints = 0;
	function fit() {
		const b = canvas.getBoundingClientRect(), dpr = globalThis.devicePixelRatio || 1;
		const w = Math.max(1, Math.round(b.width * dpr)), h = Math.max(1, Math.round(b.height * dpr));
		if (canvas.width === w && canvas.height === h) return false;
		canvas.width = w; canvas.height = h;
		return true;
	}
	fit();
	async function paintNow() {
		try {
			const p = await kernel.paint(view);
			// the picture is the main pane's: put where that pane lies on the canvas
			const pane = globalThis.__cozyclay?.mainPane?.getBoundingClientRect?.(), box = canvas.getBoundingClientRect(), dpr = globalThis.devicePixelRatio || 1;
			const dx = pane ? Math.round((pane.x - box.x) * dpr) : 0, dy = pane ? Math.round((pane.y - box.y) * dpr) : 0;
			context.putImageData(new ImageData(new Uint8ClampedArray(p.rgba.buffer, p.rgba.byteOffset, p.rgba.byteLength), p.width, p.height), dx, dy);
			const { rgba, ...record } = p;
			last = record; failed = null; paints += 1;
		} catch (error) {
			failed = String(error?.message ?? error);
		}
		return { last, failed, paints };
	}
	function request() {
		wanted = true;
		if (painting) return painting;
		painting = (async () => {
			while (wanted) { wanted = false; await paintNow(); }
			painting = null;
		})();
		return painting;
	}
	return {
		canvas, request, paintNow, fit,
		/** Resolves when no paint is in flight. */
		idle: () => painting ?? Promise.resolve(),
		info: () => ({ last, failed, paints }),
		remove() { canvas.remove(); },
	};
}
