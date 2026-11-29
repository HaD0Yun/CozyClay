// The background editor of a cutout card. It shows the card's photograph and
// paints in violet every pixel the user chose to remove; the violet layer is
// exactly what the later cut takes away, so nothing is cut behind the user's
// back. No framework: it only needs an object with the canvas methods it
// calls, so the React sidebar, a plain page and a Node test can all mount it.
import { backgroundMask, paintMask } from "./matte.js";

export const MATTE_PURPLE = [139, 92, 246];
export const MAX_ZOOM = 16;
export const MATTE_HISTORY = 7;

const PREVIEW_SIDE = 512;
const GROUND = "#141819";
const UNDERLAY = [26, 30, 32];
const PICTURE_SHARE = 0.38;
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

// Per preview pixel: the photograph flattened over the underlay (so the
// composite is opaque) and the full-resolution cell it stands for.
function buildBase(preview, full) {
	const count = preview.width * preview.height;
	const base = new Uint8ClampedArray(count * 3);
	const cells = new Uint32Array(count);
	const sx = full.width / preview.width;
	const sy = full.height / preview.height;
	for (let y = 0; y < preview.height; y += 1) {
		const fy = Math.min(full.height - 1, Math.floor(y * sy));
		for (let x = 0; x < preview.width; x += 1) {
			const i = y * preview.width + x;
			const alpha = preview.data[i * 4 + 3] / 255;
			for (let c = 0; c < 3; c += 1) {
				base[i * 3 + c] = preview.data[i * 4 + c] * alpha + UNDERLAY[c] * (1 - alpha);
			}
			cells[i] = fy * full.width + Math.min(full.width - 1, Math.floor(x * sx));
		}
	}
	return { base, cells };
}

function countMarked(layer) {
	let total = 0;
	for (let i = 0; i < layer.length; i += 1) total += layer[i];
	return total;
}

function sameLayer(a, b) {
	for (let i = 0; i < a.length; i += 1) if (a[i] !== b[i]) return false;
	return true;
}

export function createMatteEditor(canvas, options = {}) {
	const onChange = options.onChange ?? (() => {});
	const createBitmap = options.createBitmap ?? ((blob) => globalThis.createImageBitmap(blob));
	const makeCanvas = options.makeCanvas ?? defaultMakeCanvas;
	const context = canvas.getContext("2d");

	let picture = null;
	let layer = null;
	let painted = 0;
	let history = [];
	let step = -1;
	let zoom = 1;
	let center = { x: 0, y: 0 };
	let tolerance = DEFAULT_TOLERANCE;
	let brush = DEFAULT_BRUSH;
	let mode = "paint";
	let spaceHeld = false;
	let stroke = null;
	let pan = null;
	let loadToken = 0;

	const canUndo = () => Boolean(picture) && step > 0;
	const canRedo = () => Boolean(picture) && step < history.length - 1;
	const stats = () => ({
		painted,
		coverage: picture ? painted / (picture.full.width * picture.full.height) : 0,
		zoom,
		canUndo: canUndo(),
		canRedo: canRedo(),
	});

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
		const { preview, base, cells, image, surface } = picture;
		const out = image.data;
		for (let i = 0; i < cells.length; i += 1) {
			const marked = layer[cells[i]];
			for (let c = 0; c < 3; c += 1) {
				const colour = base[i * 3 + c];
				out[i * 4 + c] = marked ? colour * PICTURE_SHARE + MATTE_PURPLE[c] * (1 - PICTURE_SHARE) : colour;
			}
			out[i * 4 + 3] = 255;
		}
		surface.getContext("2d").putImageData(image, 0, 0);
		const place = placement(view);
		context.imageSmoothingEnabled = zoom < 2;
		context.drawImage(
			surface, 0, 0, preview.width, preview.height,
			place.left, place.top, preview.width * place.scale, preview.height * place.scale,
		);
		onChange(stats());
	}

	function pushHistory() {
		history = history.slice(0, step + 1);
		history.push(layer.slice());
		while (history.length > MATTE_HISTORY + 1) history.shift();
		step = history.length - 1;
	}

	function restore(index) {
		step = index;
		layer.set(history[step]);
		painted = countMarked(layer);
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
		stroke.seeds.push({ x, y });
		const changed = paintMask(layer, picture.full, { x, y, radius: stroke.radius, value: stroke.value });
		painted += stroke.value ? changed : -changed;
		return changed;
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
	// subject.
	function finishStroke() {
		const { value, before, seeds } = stroke;
		stroke = null;
		const grown = backgroundMask(picture.full, {
			points: seeds,
			tolerance,
			within: value === 0 ? before : null,
		});
		for (let i = 0; i < grown.length; i += 1) if (grown[i]) layer[i] = value;
		if (sameLayer(layer, before)) return;
		painted = countMarked(layer);
		pushHistory();
		repaint();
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
		stroke = { value: mode === "erase" ? 0 : 1, before: layer.slice(), seeds: [], last: { x: hit.x, y: hit.y }, radius: brushRadius(hit) };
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
			const { base, cells } = buildBase(preview, full);
			const image = new globalThis.ImageData(new Uint8ClampedArray(cells.length * 4), preview.width, preview.height);
			picture = { full, preview, base, cells, image, surface: makeCanvas(preview.width, preview.height) };
			layer = new Uint8Array(full.width * full.height);
			painted = 0;
			zoom = 1;
			center = { x: preview.width / 2, y: preview.height / 2 };
			stroke = pan = null;
			history = [];
			step = -1;
			pushHistory();
			repaint();
		},
		setMask(mask, width, height) {
			const fits = picture && mask && width === picture.full.width && height === picture.full.height;
			if (!fits || mask.length !== layer.length) return false;
			for (let i = 0; i < layer.length; i += 1) layer[i] = mask[i] ? 1 : 0;
			painted = countMarked(layer);
			pushHistory();
			repaint();
			return true;
		},
		autoDetect(value = tolerance) {
			if (!picture) return 0;
			setTolerance(value);
			const grown = backgroundMask(picture.full, { tolerance });
			let added = 0;
			for (let i = 0; i < grown.length; i += 1) {
				if (!grown[i] || layer[i]) continue;
				layer[i] = 1;
				added += 1;
			}
			painted += added;
			if (added > 0) pushHistory();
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
			layer.fill(0);
			painted = 0;
			pushHistory();
			repaint();
		},
		undo: () => (canUndo() ? restore(step - 1) : false),
		redo: () => (canRedo() ? restore(step + 1) : false),
		canUndo,
		canRedo,
		hasPaint: () => painted > 0,
		options() {
			if (!picture || painted === 0) return null;
			return { mask: layer.slice(), maskWidth: picture.full.width, maskHeight: picture.full.height };
		},
		dispose() {
			for (const [type, handler, flags] of listeners) canvas.removeEventListener(type, handler, flags);
		},
	};
}
