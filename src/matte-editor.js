// The background editor of a cutout card. It shows the card's photograph and
// paints in violet every pixel the user chose to remove; the violet layer is
// exactly what the later cut takes away, so nothing is cut behind the user's
// back. No framework: it only needs an object with the canvas methods it
// calls, so the React sidebar, a plain page and a Node test can all mount it.
// The pixel work is the kernel's (viewport module, crate cc-viewport matte.rs:
// one editor per loaded picture holds the preview's colours, the layer, the
// strokes, the grown regions and the history); the canvas, the pointer, zoom
// and pan stay here.
import { loadViewWasm } from "./kernel/view-wasm.js";
import { matte_open as openEditor, matte_close as closeEditor, matte_view as editorView, matte_layer as editorLayer, matte_set_mask as editorSetMask } from "./kernel/viewport/cc_viewport.js";

export const MATTE_PURPLE = [139, 92, 246];
export const MAX_ZOOM = 16;
export const MATTE_HISTORY = 7;

const PREVIEW_SIDE = 512;
const GROUND = "#141819";
const WHEEL_STEP = 1.15;
const DEFAULT_TOLERANCE = 0.18;
const DEFAULT_BRUSH = 18;

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

function pixelRatio() {
	const ratio = globalThis.devicePixelRatio;
	return typeof ratio === "number" && Number.isFinite(ratio) ? clamp(ratio, 1, 3) : 1;
}

function defaultMakeCanvas(width, height) {
	return new OffscreenCanvas(width, height);
}

// Draws the bitmap at the asked size and reads it back. The size comes from the
// caller, not from the returned data, so a surface that hands back a different
// buffer size cannot skew the geometry.
function readPixels(bitmap, width, height, makeCanvas) {
	const surface = makeCanvas(width, height);
	const context = surface.getContext("2d", { willReadFrequently: true });
	context.drawImage(bitmap, 0, 0, width, height);
	return { data: context.getImageData(0, 0, width, height).data, width, height };
}

function previewSize(width, height) {
	const longer = Math.max(width, height);
	if (longer <= PREVIEW_SIDE) return null;
	const scale = PREVIEW_SIDE / longer;
	return { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
}

export function createMatteEditor(canvas, options = {}) {
	const onChange = options.onChange ?? (() => {});
	const createBitmap = options.createBitmap ?? ((blob) => globalThis.createImageBitmap(blob));
	const makeCanvas = options.makeCanvas ?? defaultMakeCanvas;
	const context = canvas.getContext("2d");

	// picture: { full: { width, height }, preview: { width, height }, editor (the kernel's), image, surface }
	let picture = null;
	let kernel = null;
	let zoom = 1;
	let center = { x: 0, y: 0 };
	let tolerance = DEFAULT_TOLERANCE;
	let brush = DEFAULT_BRUSH;
	let mode = "paint";
	let spaceHeld = false;
	let stroke = null;
	let pan = null;
	let loadToken = 0;

	const ask = (method, params = {}) => kernel.view(method, { editor: picture.editor, ...params });
	const canUndo = () => Boolean(picture) && ask("matte.stats").canUndo;
	const canRedo = () => Boolean(picture) && ask("matte.stats").canRedo;
	const painted = () => (picture ? ask("matte.stats").painted : 0);
	const stats = () => (picture ? { ...ask("matte.stats"), zoom } : { painted: 0, coverage: 0, zoom, canUndo: false, canRedo: false });

	function stage() {
		const ratio = pixelRatio();
		const box = canvas.getBoundingClientRect();
		if (box && box.width > 0 && box.height > 0) {
			return {
				box, ratio,
				width: Math.max(1, Math.round(box.width * ratio)),
				height: Math.max(1, Math.round(box.height * ratio)),
			};
		}
		return { box, ratio, width: Math.max(1, canvas.width || 1), height: Math.max(1, canvas.height || 1) };
	}

	// Where the preview sits on the stage. On an axis where the picture is
	// narrower than the stage it is centred; where wider, the view centre is held
	// so no ground shows. The held centre is stored for the next frame.
	function placement(view) {
		const { width: pw, height: ph } = picture.preview;
		const scale = Math.min(view.width / pw, view.height / ph) * zoom;
		const axis = (size, extent, key) => {
			const drawn = extent * scale;
			if (drawn <= size) {
				center[key] = extent / 2;
				return (size - drawn) / 2;
			}
			const half = size / 2 / scale;
			center[key] = clamp(center[key], half, extent - half);
			return size / 2 - center[key] * scale;
		};
		return { scale, left: axis(view.width, pw, "x"), top: axis(view.height, ph, "y") };
	}

	function repaint() {
		if (!picture) {
			onChange(stats());
			return;
		}
		const view = stage();
		canvas.width = view.width;
		canvas.height = view.height;
		context.fillStyle = GROUND;
		context.fillRect(0, 0, view.width, view.height);
		const { preview, image, surface } = picture;
		image.data.set(editorView(picture.editor));
		surface.getContext("2d").putImageData(image, 0, 0);
		const place = placement(view);
		context.imageSmoothingEnabled = zoom < 2;
		context.drawImage(
			surface, 0, 0, preview.width, preview.height,
			place.left, place.top, preview.width * place.scale, preview.height * place.scale,
		);
		onChange(stats());
	}

	function restore(by) {
		if (!ask("matte.step", { by })) return false;
		repaint();
		return true;
	}

	// Stage point and full-resolution picture point of a pointer or wheel event.
	function locate(event) {
		const view = stage();
		const place = placement(view);
		const sx = (event.clientX - (view.box?.left ?? 0)) * view.ratio;
		const sy = (event.clientY - (view.box?.top ?? 0)) * view.ratio;
		const px = (sx - place.left) / place.scale;
		const py = (sy - place.top) / place.scale;
		const { preview, full } = picture;
		return {
			view, place, sx, sy, px, py,
			x: px * (full.width / preview.width),
			y: py * (full.height / preview.height),
			inside: px >= 0 && py >= 0 && px <= preview.width && py <= preview.height,
		};
	}

	// Keeps the preview point under stage point (sx, sy) in place while zooming.
	function zoomAbout(view, sx, sy, factor) {
		const before = placement(view);
		const px = (sx - before.left) / before.scale;
		const py = (sy - before.top) / before.scale;
		zoom = clamp(zoom * factor, 1, MAX_ZOOM);
		const scale = Math.min(view.width / picture.preview.width, view.height / picture.preview.height) * zoom;
		center = { x: px - (sx - view.width / 2) / scale, y: py - (sy - view.height / 2) / scale };
		repaint();
	}

	// The brush keeps its on-screen size: CSS diameter to stage pixels, through
	// the display scale, up to full resolution.
	function brushRadius(hit) {
		const toFull = picture.full.width / picture.preview.width;
		return Math.max(1, ((brush / 2) * hit.view.ratio / hit.place.scale) * toFull);
	}

	function dab(x, y) {
		return ask("matte.dab", { x, y, radius: stroke.radius });
	}

	function strokeTo(hit) {
		const dx = hit.x - stroke.last.x;
		const dy = hit.y - stroke.last.y;
		const spacing = Math.max(1, stroke.radius * 0.4);
		const steps = Math.max(1, Math.ceil(Math.hypot(dx, dy) / spacing));
		let changed = 0;
		for (let n = 1; n <= steps; n += 1) {
			changed += dab(stroke.last.x + (dx * n) / steps, stroke.last.y + (dy * n) / steps);
		}
		stroke.last = { x: hit.x, y: hit.y };
		if (changed) repaint();
	}

	// Ends a stroke by growing the same colour region the automatic pass uses
	// from every point it touched. The eraser is fenced to what was marked before
	// the stroke, so it gives back a wrongly taken region without eating the
	// subject (the kernel's matte.finish).
	function finishStroke() {
		stroke = null;
		if (ask("matte.finish", { tolerance })) repaint();
	}

	function releaseCapture(event) {
		if (canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture?.(event.pointerId);
	}

	function onPointerDown(event) {
		if (!picture) return;
		const hit = locate(event);
		if (!hit.inside) return;
		event.preventDefault?.();
		try {
			canvas.setPointerCapture?.(event.pointerId);
		} catch {
			// A pointer the browser no longer tracks cannot be captured; the stroke still works.
		}
		if (event.button === 1 || spaceHeld) {
			pan = { x: event.clientX, y: event.clientY };
			return;
		}
		stroke = { last: { x: hit.x, y: hit.y }, radius: brushRadius(hit) };
		ask("matte.stroke", { value: mode === "erase" ? 0 : 1 });
		if (dab(hit.x, hit.y)) repaint();
	}

	function onPointerMove(event) {
		if (!picture) return;
		if (pan) {
			const view = stage();
			const { scale } = placement(view);
			center.x -= ((event.clientX - pan.x) * view.ratio) / scale;
			center.y -= ((event.clientY - pan.y) * view.ratio) / scale;
			pan = { x: event.clientX, y: event.clientY };
			repaint();
			return;
		}
		if (stroke) strokeTo(locate(event));
	}

	function onPointerEnd(event) {
		if (!picture || (!pan && !stroke)) return;
		if (stroke) finishStroke();
		pan = null;
		releaseCapture(event);
	}

	function onWheel(event) {
		if (!picture) return;
		event.preventDefault?.();
		const hit = locate(event);
		zoomAbout(hit.view, hit.sx, hit.sy, event.deltaY < 0 ? WHEEL_STEP : 1 / WHEEL_STEP);
	}

	// Space held turns a drag into a pan; other keys belong to the page.
	const onKeyDown = (event) => { if (event.key === " ") spaceHeld = true; };
	const onKeyUp = (event) => { if (event.key === " ") spaceHeld = false; };

	const listeners = [
		["pointerdown", onPointerDown],
		["pointermove", onPointerMove],
		["pointerup", onPointerEnd],
		["pointercancel", onPointerEnd],
		["pointerleave", onPointerEnd],
		["wheel", onWheel, { passive: false }],
		["keydown", onKeyDown],
		["keyup", onKeyUp],
	];
	for (const [type, handler, flags] of listeners) canvas.addEventListener(type, handler, flags);

	const setTolerance = (value) => {
		tolerance = clamp(Number(value) || 0, 0.01, 0.9);
	};

	return {
		async load(asset) {
			const token = ++loadToken;
			kernel ??= await loadViewWasm();
			const bitmap = await createBitmap(new globalThis.Blob([asset.bytes], { type: asset.type }));
			let full;
			let preview;
			try {
				full = readPixels(bitmap, bitmap.width, bitmap.height, makeCanvas);
				const reduced = previewSize(full.width, full.height);
				preview = reduced ? readPixels(bitmap, reduced.width, reduced.height, makeCanvas) : full;
			} finally {
				bitmap.close?.();
			}
			// A newer load started while this one decoded; it owns the editor now.
			if (token !== loadToken) return;
			if (picture) closeEditor(picture.editor);
			const editor = openEditor(full.data, full.width, full.height, preview.data, preview.width, preview.height);
			const image = new globalThis.ImageData(new Uint8ClampedArray(preview.width * preview.height * 4), preview.width, preview.height);
			picture = { full: { width: full.width, height: full.height }, preview: { width: preview.width, height: preview.height }, editor, image, surface: makeCanvas(preview.width, preview.height) };
			zoom = 1;
			center = { x: preview.width / 2, y: preview.height / 2 };
			stroke = pan = null;
			repaint();
		},
		setMask(mask, width, height) {
			if (!picture || !mask || !editorSetMask(picture.editor, Uint8Array.from(mask), width, height)) return false;
			repaint();
			return true;
		},
		autoDetect(value = tolerance) {
			if (!picture) return 0;
			setTolerance(value);
			const added = ask("matte.auto", { tolerance });
			repaint();
			return added;
		},
		zoomBy(factor) {
			if (!picture) return;
			const view = stage();
			zoomAbout(view, view.width / 2, view.height / 2, factor);
		},
		fit() {
			zoom = 1;
			if (picture) center = { x: picture.preview.width / 2, y: picture.preview.height / 2 };
			repaint();
		},
		zoom: () => zoom,
		setTolerance,
		setBrush(value) {
			brush = clamp(Number(value) || 2, 2, 200);
		},
		setMode(next) {
			mode = next === "erase" ? "erase" : "paint";
		},
		mode: () => mode,
		tolerance: () => tolerance,
		clear() {
			if (!picture) return;
			ask("matte.clear");
			repaint();
		},
		undo: () => (picture ? restore(-1) : false),
		redo: () => (picture ? restore(1) : false),
		canUndo,
		canRedo,
		hasPaint: () => painted() > 0,
		options() {
			if (!picture || painted() === 0) return null;
			return { mask: editorLayer(picture.editor), maskWidth: picture.full.width, maskHeight: picture.full.height };
		},
		dispose() {
			for (const [type, handler, flags] of listeners) canvas.removeEventListener(type, handler, flags);
			if (picture) closeEditor(picture.editor);
			picture = null;
		},
	};
}
