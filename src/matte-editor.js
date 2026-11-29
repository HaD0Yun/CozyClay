// The background ("matte") editor: the photograph of a cutout card, with the
// pixels that will be removed shown in violet.
//
// What is purple is exactly what goes, whatever its share of the picture.
// A brush stroke is a set of seeds: on release the same region growth as the
// automatic pass runs from every point the stroke touched. The eraser is that
// same growth fenced to the current selection, so a whole region taken by
// mistake comes back with one stroke. The editor opens on the untouched
// picture; nothing is cut until the user asks for it.
//
// The paint (mask) layer is kept at the picture's full resolution. Display and
// pointer work use a preview at most EDIT_PREVIEW_MAX pixels on its longer side.
//
// No framework: the React sidebar and a plain-DOM bench both mount it on a
// canvas.
import { backgroundMask, paintMask } from './matte.js';

export const MATTE_PURPLE = [139, 92, 246];
const OVERLAY_ALPHA = 0.62;
const STAGE_GROUND = '#141819';
const UNDERLAY = [26, 30, 32];

// The preview is at most this wide; the paint layer stays at full resolution.
const EDIT_PREVIEW_MAX = 512;
// Zoom 1 is the whole picture (no zooming out past fit); the top puts a
// preview pixel under a fingertip.
const MIN_ZOOM = 1;
export const MAX_ZOOM = 16;
// Undo steps: the history holds the current state plus this many earlier ones.
export const MATTE_HISTORY = 7;

const WHEEL_STEP = 1.15;
const DEFAULT_TOLERANCE = 0.18;
const DEFAULT_BRUSH = 18;

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const clampTolerance = (value) => clamp(Number(value) || 0, 0.01, 0.9);

function readPixels(makeCanvas, bitmap, width, height) {
	const surface = makeCanvas(width, height);
	const context = surface.getContext('2d', { willReadFrequently: true });
	context.drawImage(bitmap, 0, 0, width, height);
	return { data: context.getImageData(0, 0, width, height).data, width, height };
}

function previewSize(width, height) {
	const longer = Math.max(width, height);
	if (longer <= EDIT_PREVIEW_MAX) return null;
	return {
		width: Math.max(1, Math.round((width * EDIT_PREVIEW_MAX) / longer)),
		height: Math.max(1, Math.round((height * EDIT_PREVIEW_MAX) / longer)),
	};
}

export function createMatteEditor(
	canvas,
	{
		onChange = () => {},
		createBitmap = globalThis.createImageBitmap,
		makeCanvas = (width, height) => new OffscreenCanvas(width, height),
	} = {},
) {
	let full = null;
	let preview = null;
	let paint = null;
	let buffer = null;
	let tolerance = DEFAULT_TOLERANCE;
	let brush = DEFAULT_BRUSH;
	let mode = 'paint';
	let zoom = 1;
	let centre = { x: 0, y: 0 };
	let spaceHeld = false;
	let pan = null;
	let stroke = null;
	let history = [];
	let cursor = -1;

	function measure() {
		const rect = canvas.getBoundingClientRect();
		const dpr = clamp(Number(globalThis.devicePixelRatio) || 1, 1, 3);
		const cssWidth = rect.width || canvas.width || 1;
		const cssHeight = rect.height || canvas.height || 1;
		const stageWidth = Math.max(1, Math.round(rect.width ? cssWidth * dpr : cssWidth));
		const stageHeight = Math.max(1, Math.round(rect.height ? cssHeight * dpr : cssHeight));
		return { rect, dpr, stageWidth, stageHeight };
	}

	function placement(stage = measure()) {
		const fit = Math.min(stage.stageWidth / preview.width, stage.stageHeight / preview.height);
		const scale = fit * clamp(zoom, MIN_ZOOM, MAX_ZOOM);
		const axis = (value, size, stageSize) => {
			const span = size * scale;
			if (span < stageSize) return size / 2;
			const half = stageSize / 2 / scale;
			return clamp(value, half, size - half);
		};
		const cx = axis(centre.x, preview.width, stage.stageWidth);
		const cy = axis(centre.y, preview.height, stage.stageHeight);
		return {
			...stage,
			scale,
			cx,
			cy,
			left: stage.stageWidth / 2 - cx * scale,
			top: stage.stageHeight / 2 - cy * scale,
			ratio: full.width / preview.width,
		};
	}

	function toPicture(event, place = placement()) {
		const sx = (event.clientX - place.rect.left) * place.dpr;
		const sy = (event.clientY - place.rect.top) * place.dpr;
		const inside = sx >= place.left && sx <= place.left + preview.width * place.scale
			&& sy >= place.top && sy <= place.top + preview.height * place.scale;
		return {
			x: ((sx - place.left) / place.scale) * place.ratio,
			y: ((sy - place.top) / place.scale) * place.ratio,
			inside,
		};
	}

	function brushRadius(place = placement()) {
		return Math.max(1, ((brush * place.dpr) / 2 / place.scale) * place.ratio);
	}

	function countPainted() {
		let count = 0;
		for (let index = 0; index < paint.length; index += 1) count += paint[index];
		return count;
	}

	const canUndo = () => cursor > 0;
	const canRedo = () => cursor >= 0 && cursor < history.length - 1;

	function report() {
		if (!paint) {
			onChange({ painted: 0, coverage: 0, zoom: 1, canUndo: false, canRedo: false });
			return;
		}
		const painted = countPainted();
		onChange({ painted, coverage: painted / paint.length, zoom, canUndo: canUndo(), canRedo: canRedo() });
	}

	function composite() {
		const { width, height, data } = preview;
		const ratio = full.width / width;
		const ratioY = full.height / height;
		const out = new Uint8ClampedArray(width * height * 4);
		for (let y = 0; y < height; y += 1) {
			const fy = Math.min(full.height - 1, Math.floor(y * ratioY));
			for (let x = 0; x < width; x += 1) {
				const at = (y * width + x) * 4;
				const alpha = data[at + 3] / 255;
				const fx = Math.min(full.width - 1, Math.floor(x * ratio));
				const marked = paint[fy * full.width + fx] === 1;
				for (let channel = 0; channel < 3; channel += 1) {
					let value = data[at + channel] * alpha + UNDERLAY[channel] * (1 - alpha);
					if (marked) value = value * (1 - OVERLAY_ALPHA) + MATTE_PURPLE[channel] * OVERLAY_ALPHA;
					out[at + channel] = value;
				}
				out[at + 3] = 255;
			}
		}
		if (!buffer || buffer.width !== width || buffer.height !== height) buffer = makeCanvas(width, height);
		buffer.getContext('2d').putImageData(new ImageData(out, width, height), 0, 0);
	}

	function repaint() {
		if (!full) {
			report();
			return;
		}
		composite();
		const place = placement();
		centre = { x: place.cx, y: place.cy };
		canvas.width = place.stageWidth;
		canvas.height = place.stageHeight;
		const context = canvas.getContext('2d', { willReadFrequently: true });
		context.fillStyle = STAGE_GROUND;
		context.fillRect(0, 0, place.stageWidth, place.stageHeight);
		context.imageSmoothingEnabled = zoom < 2;
		context.drawImage(
			buffer, 0, 0, preview.width, preview.height,
			place.left, place.top, preview.width * place.scale, preview.height * place.scale,
		);
		report();
	}

	function record() {
		history = history.slice(0, cursor + 1);
		history.push(paint.slice());
		while (history.length > MATTE_HISTORY + 1) history.shift();
		cursor = history.length - 1;
	}

	function step(delta) {
		if (!full) return false;
		const next = cursor + delta;
		if (next < 0 || next >= history.length) return false;
		cursor = next;
		paint.set(history[cursor]);
		repaint();
		return true;
	}

	function zoomAt(clientX, clientY, nextZoom) {
		if (!full) return;
		const before = placement();
		const sx = (clientX - before.rect.left) * before.dpr;
		const sy = (clientY - before.rect.top) * before.dpr;
		const px = (sx - before.left) / before.scale;
		const py = (sy - before.top) / before.scale;
		zoom = clamp(nextZoom, MIN_ZOOM, MAX_ZOOM);
		const scale = Math.min(before.stageWidth / preview.width, before.stageHeight / preview.height) * zoom;
		centre = {
			x: px - (sx - before.stageWidth / 2) / scale,
			y: py - (sy - before.stageHeight / 2) / scale,
		};
		repaint();
	}

	function dab(x, y, radius, value) {
		stroke.seeds.push({ x, y });
		return paintMask(paint, full, { x, y, radius, value }) > 0;
	}

	function strokeTo(point) {
		const radius = brushRadius();
		const value = mode === 'erase' ? 0 : 1;
		const from = stroke.last;
		const distance = Math.hypot(point.x - from.x, point.y - from.y);
		const steps = Math.max(1, Math.ceil(distance / Math.max(1, 0.4 * radius)));
		let changed = false;
		for (let index = 1; index <= steps; index += 1) {
			const t = index / steps;
			if (dab(from.x + (point.x - from.x) * t, from.y + (point.y - from.y) * t, radius, value)) changed = true;
		}
		stroke.last = { x: point.x, y: point.y };
		if (changed) repaint();
	}

	function onPointerDown(event) {
		if (!full) return;
		const point = toPicture(event);
		if (!point.inside) return;
		event.preventDefault?.();
		canvas.setPointerCapture?.(event.pointerId);
		if (event.button === 1 || spaceHeld) {
			pan = { x: event.clientX, y: event.clientY, pointerId: event.pointerId };
			return;
		}
		stroke = { before: paint.slice(), seeds: [], last: { x: point.x, y: point.y }, pointerId: event.pointerId };
		const value = mode === 'erase' ? 0 : 1;
		if (dab(point.x, point.y, brushRadius(), value)) repaint();
	}

	function onPointerMove(event) {
		if (pan) {
			const place = placement();
			centre = {
				x: place.cx - ((event.clientX - pan.x) * place.dpr) / place.scale,
				y: place.cy - ((event.clientY - pan.y) * place.dpr) / place.scale,
			};
			pan.x = event.clientX;
			pan.y = event.clientY;
			repaint();
		} else if (stroke) {
			strokeTo(toPicture(event));
		}
	}

	function release(pointerId) {
		if (canvas.hasPointerCapture?.(pointerId)) canvas.releasePointerCapture?.(pointerId);
	}

	function onPointerUp(event) {
		if (pan) {
			pan = null;
			release(event.pointerId);
			return;
		}
		if (!stroke) return;
		const value = mode === 'erase' ? 0 : 1;
		const reached = backgroundMask(full, {
			points: stroke.seeds,
			tolerance,
			within: mode === 'erase' ? stroke.before : null,
		});
		let changed = false;
		for (let index = 0; index < reached.length; index += 1) {
			if (reached[index] && paint[index] !== value) {
				paint[index] = value;
				changed = true;
			}
		}
		if (!changed) changed = paint.some((cell, index) => cell !== stroke.before[index]);
		stroke = null;
		if (changed) {
			record();
			repaint();
		}
		release(event.pointerId);
	}

	function onWheel(event) {
		if (!full) return;
		event.preventDefault?.();
		zoomAt(event.clientX, event.clientY, zoom * (event.deltaY < 0 ? WHEEL_STEP : 1 / WHEEL_STEP));
	}

	function onKeyDown(event) {
		if (event.key === ' ') spaceHeld = true;
	}

	function onKeyUp(event) {
		if (event.key === ' ') spaceHeld = false;
	}

	const listeners = [
		['pointerdown', onPointerDown],
		['pointermove', onPointerMove],
		['pointerup', onPointerUp],
		['pointercancel', onPointerUp],
		['pointerleave', onPointerUp],
		['wheel', onWheel, { passive: false }],
		['keydown', onKeyDown],
		['keyup', onKeyUp],
	];
	for (const [type, handler, options] of listeners) canvas.addEventListener(type, handler, options);

	return {
		async load(asset) {
			const bitmap = await createBitmap(new Blob([asset.bytes], { type: asset.type }));
			try {
				const picture = readPixels(makeCanvas, bitmap, bitmap.width, bitmap.height);
				const reduced = previewSize(picture.width, picture.height);
				full = picture;
				preview = reduced
					? readPixels(makeCanvas, bitmap, reduced.width, reduced.height)
					: { data: picture.data, width: picture.width, height: picture.height };
			} finally {
				bitmap.close?.();
			}
			paint = new Uint8Array(full.width * full.height);
			zoom = 1;
			centre = { x: preview.width / 2, y: preview.height / 2 };
			buffer = null;
			pan = null;
			stroke = null;
			history = [];
			cursor = -1;
			record();
			repaint();
		},
		setMask(mask, width, height) {
			if (!full || !mask || width !== full.width || height !== full.height) return false;
			paint.set(mask);
			record();
			repaint();
			return true;
		},
		autoDetect(value = tolerance) {
			if (!full) return 0;
			tolerance = clampTolerance(value);
			const reached = backgroundMask(full, { tolerance });
			let added = 0;
			for (let index = 0; index < reached.length; index += 1) {
				if (reached[index] && !paint[index]) {
					paint[index] = 1;
					added += 1;
				}
			}
			if (added) record();
			repaint();
			return added;
		},
		zoomBy(factor) {
			if (!full) return;
			const { rect, dpr, stageWidth, stageHeight } = measure();
			zoomAt(rect.left + stageWidth / 2 / dpr, rect.top + stageHeight / 2 / dpr, zoom * factor);
		},
		fit() {
			zoom = 1;
			centre = preview ? { x: preview.width / 2, y: preview.height / 2 } : { x: 0, y: 0 };
			repaint();
		},
		zoom: () => zoom,
		setTolerance(value) {
			tolerance = clampTolerance(value);
		},
		setBrush(value) {
			brush = clamp(Number(value) || 1, 2, 200);
		},
		setMode(next) {
			mode = next === 'erase' ? 'erase' : 'paint';
		},
		mode: () => mode,
		tolerance: () => tolerance,
		clear() {
			if (!full) return;
			paint.fill(0);
			record();
			repaint();
		},
		undo: () => step(-1),
		redo: () => step(1),
		canUndo,
		canRedo,
		hasPaint: () => Boolean(paint && paint.includes(1)),
		options() {
			if (!full || !paint.includes(1)) return null;
			return { mask: paint, maskWidth: full.width, maskHeight: full.height };
		},
		dispose() {
			for (const [type, handler, options] of listeners) canvas.removeEventListener(type, handler, options);
		},
	};
}
