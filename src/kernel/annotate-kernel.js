// The annotated picture Send attaches to a message with marks (context-chips.js `captureAnnotatedImage`): the kernel
// view's picture of the main pane as last painted, the marks drawn into it through the camera it was drawn with, scaled
// to at most 1280 px wide and each mark's number painted on, all by the viewport module (crate cc-viewport,
// annotate.rs); the page only reads the pixels off its canvas and encodes the JPEG. Registered by view-shadow.js.

/** A mark as the module reads it: its number, its points, the anchor a mark made off the stage carries. */
const asPoint = (p) => [p.x, p.y, p.z];
const markOf = (mark) => ({ n: mark.n, points: (mark.points ?? []).map(asPoint), anchor: mark.local?.anchor ? asPoint(mark.local.anchor) : null });

/**
 * The annotated picture as a JPEG data URL, or null when the view has not been painted. `kernel`: view-wasm.js's
 * module; `canvas`: the viewport canvas (view-canvas.js); `painted`: the last paint's record (its width and height);
 * `camera`: the active camera as the session answers it (view-shadow.js `camera("active")`); `marks`: readMarks();
 * `highlighted`: the hovered mark's number.
 */
export function annotatedView({ kernel, canvas, painted, camera, marks, highlighted = null }) {
	if (!camera || !painted?.width || !painted?.height) return null;
	// where the main pane's picture lies on the canvas (view-canvas.js paintNow puts it there)
	const dpr = globalThis.devicePixelRatio || 1, pane = globalThis.__cozyclay?.mainPane?.getBoundingClientRect?.(), box = canvas.getBoundingClientRect();
	const dx = pane ? Math.round((pane.x - box.x) * dpr) : 0, dy = pane ? Math.round((pane.y - box.y) * dpr) : 0;
	// the canvas's pixels as shown (a WebGPU canvas keeps its last frame for a copy; a 2D canvas its own pixels)
	const copy = document.createElement("canvas");
	copy.width = painted.width;
	copy.height = painted.height;
	const copied = copy.getContext("2d");
	copied.drawImage(canvas, dx, dy, painted.width, painted.height, 0, 0, painted.width, painted.height);
	const source = copied.getImageData(0, 0, painted.width, painted.height);
	const out = kernel.annotate(source.data, painted.width, painted.height, {
		world: camera.matrixWorld.elements, projection: camera.projectionMatrix.elements, dpr, highlighted, marks: marks.map(markOf),
	});
	const picture = document.createElement("canvas");
	picture.width = out.width;
	picture.height = out.height;
	picture.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(out.rgba.buffer, out.rgba.byteOffset, out.rgba.byteLength), out.width, out.height), 0, 0);
	return picture.toDataURL("image/jpeg", 0.85);
}
