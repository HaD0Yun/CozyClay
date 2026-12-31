import { viewWaits } from "./picture-first.js";

// Sample the middle of each tile's time span. A single-frame insert gets
// one picture, even at full zoom. Keep very small strips readable as labels.
export function stripFrames({ startFrame, endFrame }, width, height, aspect) {
	if (width < 14 || height < 18) return [];
	const duration = endFrame - startFrame + 1;
	const pitch = Math.max(86, height * aspect * .82);
	const count = Math.min(64, duration, Math.max(1, Math.round(width / pitch)));
	return Array.from({ length: count }, (_, i) => startFrame + Math.floor((i + 0.5) * duration / count));
}

export function thumbnailSize(aspect, displayHeight) {
	// Three backing sizes keep adjacent tiles on the same target at high DPI.
	const displayEdge = displayHeight * Math.max(aspect, 1);
	const edge = displayEdge <= 128 ? 192 : displayEdge <= 256 ? 384 : 576;
	const height = Math.round(edge / Math.max(1, aspect));
	return { width: Math.round(height * aspect), height };
}

// One small render target for the entire lane. A mounted canvas is its
// own cache. A scroll or playhead update never reads pixels a second time.
export function createFilmstripQueue() {
	const jobs = new Map();
	const pending = new Set();
	let source, target, targetHeight, observer, timer, raf, attempts = 0;

	function rest() {
		clearTimeout(timer);
		cancelAnimationFrame(raf);
		target?.dispose();
		target = null;
	}

	// The capture API can be attached before the first stage frame places
	// the camera. Start the strip on the same frame clock as later tiles.
	function nextFrame() {
		raf = requestAnimationFrame(step);
	}

	function schedule() {
		rest();
		attempts = 0;
		if (!source?.paused && pending.size) timer = setTimeout(nextFrame, 160);
	}

	function step() {
		if (!pending.size || !source || source.paused) return rest();
		// Someone waits for a picture of this stage: the strip comes after it, like the view.
		if (viewWaits()) {
			rest();
			timer = setTimeout(nextFrame, 160);
			return;
		}
		const canvas = pending.values().next().value;
		const tile = jobs.get(canvas);
		const size = tile.size;
		try {
			if (!target || targetHeight !== size.height) {
				target?.dispose();
				target = source.open(size);
				targetHeight = size.height;
			}
			const pixels = target && source.draw(tile.frame, target);
			// The WebGL canvas can mount after the shell or suspend for assets.
			if (!pixels) {
				rest();
				if (++attempts < 50) timer = setTimeout(nextFrame, 200);
				return;
			}
			attempts = 0;
			const bytes = new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength);
			canvas.width = size.width;
			canvas.height = size.height;
			canvas.getContext("2d").putImageData(new ImageData(bytes, size.width, size.height), 0, 0);
			tile.revision = source.revision;
			canvas.dataset.frame = tile.frame;
		} catch (error) {
			// A broken scene must leave the cut and its controls usable.
			canvas.getContext("2d")?.clearRect(0, 0, canvas.width, canvas.height);
			delete canvas.dataset.frame;
			console.warn("Could not draw shot preview", error);
		}
		pending.delete(canvas);
		if (pending.size) nextFrame();
		else rest();
	}

	function update(canvas, tile) {
		if (tile.visible && tile.revision !== source?.revision) pending.add(canvas);
		else pending.delete(canvas);
	}

	function intersect(entries) {
		for (const { target: canvas, isIntersecting } of entries) {
			const tile = jobs.get(canvas);
			if (!tile) continue;
			tile.visible = isIntersecting;
			update(canvas, tile);
		}
		schedule();
	}

	return {
		configure(next) {
			const changed = next.revision !== source?.revision || next.paused !== source?.paused;
			source = next;
			if (!changed) return;
			for (const [canvas, tile] of jobs) update(canvas, tile);
			schedule();
		},
		mount(canvas, frame, size) {
			delete canvas.dataset.frame;
			jobs.set(canvas, { frame, size });
			observer ??= new IntersectionObserver(intersect);
			observer.observe(canvas);
			return () => {
				observer.unobserve(canvas);
				jobs.delete(canvas);
				pending.delete(canvas);
				if (!pending.size) rest();
				if (!jobs.size) observer.disconnect();
			};
		},
	};
}
