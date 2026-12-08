// The viewport canvas drawn by the kernel (page switch COZYCLAY_KERNEL_VIEW=1): a canvas laid over the main pane of
// the three.js canvas, showing the Rust session's picture (cc-viewport: cc-view's draw, cc-gpu on WebGPU). It takes no
// pointer events: the page's DOM events still reach the window and the canvas listeners, and the session takes them
// first (view-shadow.js). The three.js canvas keeps running under it (its pickers, the shot inset, pose editing).

/** The main pane's rectangle in CSS pixels (`__cozyclay.mainPane`), or the engine canvas's when there is none. */
function paneRect() {
	const pane = globalThis.__cozyclay?.mainPane ?? document.querySelector("canvas[data-engine]");
	const r = pane?.getBoundingClientRect?.();
	return r && r.width > 0 && r.height > 0 ? r : null;
}

/**
 * A painter for the session `view` of `kernel` (view-wasm.js): `request()` asks for a paint (one at a time, the last
 * request wins), `paintNow()` paints and answers the paint's record, `remove()` takes the canvas away.
 */
export function kernelCanvas({ kernel, view }) {
	const engine = document.querySelector("canvas[data-engine]");
	const canvas = document.createElement("canvas");
	canvas.dataset.kernelView = "1";
	Object.assign(canvas.style, { position: "fixed", pointerEvents: "none", left: "0px", top: "0px", width: "0px", height: "0px" });
	// right after the engine canvas: above it, under every overlay the page puts after it
	if (engine?.parentNode) engine.parentNode.insertBefore(canvas, engine.nextSibling);
	else document.body.appendChild(canvas);
	const context = canvas.getContext("2d");
	let painting = null, wanted = false, last = null, failed = null, paints = 0;
	const place = () => {
		const r = paneRect();
		if (!r) return;
		Object.assign(canvas.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.width}px`, height: `${r.height}px` });
	};
	async function paintNow() {
		place();
		try {
			const p = await kernel.paint(view);
			if (canvas.width !== p.width) canvas.width = p.width;
			if (canvas.height !== p.height) canvas.height = p.height;
			context.putImageData(new ImageData(new Uint8ClampedArray(p.rgba.buffer, p.rgba.byteOffset, p.rgba.byteLength), p.width, p.height), 0, 0);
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
	addEventListener("resize", request);
	return {
		canvas, request, paintNow,
		/** Resolves when no paint is in flight. */
		idle: () => painting ?? Promise.resolve(),
		info: () => ({ last, failed, paints }),
		remove() { removeEventListener("resize", request); canvas.remove(); },
	};
}
