// The viewport canvas drawn by the kernel: the page's one viewport canvas, in
// the stage where the three.js canvas stood (App.jsx's host element), the same size (the stage's box, its drawing
// buffer that box times the device pixel ratio, as the three.js canvas had it), marked `data-engine` as that canvas
// was, so the page's hooks and tools find it the same way. It takes the pointer (view-shadow.js listens on it). It
// shows the Rust session's picture (cc-viewport: cc-view's draw, cc-gpu on WebGPU) in the main pane's rectangle:
// drawn by the module straight into the canvas's own WebGPU texture (`present`), nothing read back; a canvas that
// gives no WebGPU context shows the picture read back (`paint`) and put on a 2D context, as before.

/**
 * A painter for the session `view` of `kernel` (view-wasm.js) in `host`: `request()` asks for a paint (one at a
 * time, the last request wins), `paintNow()` paints and answers the paint's record, `presentNow()` draws a WebGPU
 * canvas again in the caller's task (for a reader of its pixels), `fit()` sizes the drawing buffer
 * to the canvas box (answers whether it changed), `remove()` takes the canvas away.
 */
export function kernelCanvas({ kernel, view, host }) {
	const canvas = document.createElement("canvas");
	canvas.dataset.engine = "cc-viewport";
	canvas.dataset.kernelView = "1";
	// the three.js canvas's own box (react-three-fiber: a block that fills its container)
	Object.assign(canvas.style, { display: "block", width: "100%", height: "100%", touchAction: "none" });
	host.appendChild(canvas);
	// the canvas's context, taken at the first paint (the device is open then): "webgpu" when the module draws into
	// it, "2d" when the picture is read back and put
	let context = null, stage = null;
	const surface = () => {
		if (stage) return stage;
		if (kernel.attach && kernel.present) {
			try { kernel.attach(view, canvas); stage = "webgpu"; return stage; }
			catch (error) { console.warn("kernel view: the stage canvas gives no WebGPU context; its picture is read back", error); }
		}
		context = canvas.getContext("2d");
		stage = "2d";
		return stage;
	};
	let painting = null, wanted = false, removed = false, last = null, failed = null, paints = 0;
	function fit() {
		const b = canvas.getBoundingClientRect(), dpr = globalThis.devicePixelRatio || 1;
		const w = Math.max(1, Math.round(b.width * dpr)), h = Math.max(1, Math.round(b.height * dpr));
		if (canvas.width === w && canvas.height === h) return false;
		canvas.width = w; canvas.height = h;
		return true;
	}
	fit();
	// the main pane's corner on the canvas's drawing buffer: the picture is the main pane's, put where that pane lies
	const corner = () => {
		const pane = globalThis.__cozyclay?.mainPane?.getBoundingClientRect?.(), box = canvas.getBoundingClientRect(), dpr = globalThis.devicePixelRatio || 1;
		return pane ? [Math.round((pane.x - box.x) * dpr), Math.round((pane.y - box.y) * dpr)] : [0, 0];
	};
	async function paintNow() {
		try {
			const [dx, dy] = corner();
			if (surface() === "webgpu") last = kernel.present(view, dx, dy, canvas);
			else {
				const p = await kernel.paint(view);
				context.putImageData(new ImageData(new Uint8ClampedArray(p.rgba.buffer, p.rgba.byteOffset, p.rgba.byteLength), p.width, p.height), dx, dy);
				const { rgba, ...record } = p;
				last = record;
			}
			failed = null; paints += 1;
		} catch (error) {
			failed = String(error?.message ?? error);
		}
		return { last, failed, paints };
	}
	/**
	 * Draws the session into a WebGPU canvas now, in this task (answers whether it drew): a copy of a WebGPU canvas
	 * (drawImage, toDataURL) holds the picture only in the task that drew it, so a reader of the canvas's pixels calls
	 * this first. A 2D canvas keeps its pixels: nothing to do.
	 */
	function presentNow() {
		try {
			if (surface() !== "webgpu") return false;
			const [dx, dy] = corner();
			last = kernel.present(view, dx, dy, canvas);
			failed = null; paints += 1;
			return true;
		} catch (error) {
			failed = String(error?.message ?? error);
			return false;
		}
	}
	function request() {
		if (removed) return Promise.resolve();
		wanted = true;
		if (painting) return painting;
		painting = (async () => {
			try {
				while (wanted && !removed) {
					wanted = false;
					const result = await paintNow();
					// present() submits work synchronously. While the GPU is drawing, later
					// requests replace the waiting frame, preserving the final pointer release.
					if (stage === "webgpu" && !result.failed) await kernel.frameDone();
				}
			} catch (error) {
				failed = String(error?.message ?? error);
			} finally {
				painting = null;
			}
		})();
		return painting;
	}
	return {
		canvas, request, paintNow, presentNow, fit,
		/** Resolves when no paint is in flight. */
		idle: () => painting ?? Promise.resolve(),
		info: () => ({ last, failed, paints }),
		/** How the canvas shows the picture: "webgpu" (drawn into it), "2d" (read back and put), null before a paint. */
		stage: () => stage,
		remove() { removed = true; if (stage === "webgpu") kernel.detach?.(view); canvas.remove(); },
	};
}
