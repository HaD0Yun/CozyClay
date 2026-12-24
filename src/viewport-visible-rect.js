const shown = (rect) => Boolean(rect && rect.width > 0 && rect.height > 0);

/** The part of the canvas that no bar, column, sheet or timeline lies over. */
function openArea({ canvas, leftColumn, rightColumn, topbar, header, dock }) {
	if (!canvas) return null;
	const wide = (rect) => rect.width > canvas.width * 0.5;
	let { left, right, top, bottom } = canvas;
	// In the narrow layout the header is a rail down one edge: it does not lower the top.
	for (const bar of [topbar, header]) if (shown(bar) && bar.width > bar.height) top = Math.max(top, bar.bottom);
	if (shown(dock)) bottom = Math.min(bottom, dock.top);
	// Each panel takes the side it stands on: a column at an edge, or a full-width sheet above the timeline.
	for (const panel of [leftColumn, rightColumn].filter(shown)) {
		if (wide(panel) && panel.top > top) bottom = Math.min(bottom, panel.top);
		else if (panel.left + panel.right > canvas.left + canvas.right) right = Math.min(right, panel.left);
		else left = Math.max(left, panel.right);
	}
	return right - left < 50 || bottom - top < 50 ? null : { left, top, right, bottom, width: right - left, height: bottom - top, canvas };
}

/** The same area, measured on the page. */
export function openAreaOnPage(canvas) {
	const rectOf = (selector) => document.querySelector(selector)?.getBoundingClientRect();
	return openArea({
		canvas,
		leftColumn: rectOf(".studio-left-column"),
		rightColumn: rectOf(".studio-right-column"),
		topbar: rectOf(".topbar"),
		header: rectOf(".viewport-titlebar"),
		dock: rectOf(".studio-dock-slot"),
	});
}

/** The camera offset that puts the picture in the middle of the open area. */
export function visibleViewOffset(rects, aspect) {
	const { canvas } = rects;
	if (!canvas || !Number.isFinite(aspect) || aspect <= 0) return null;
	return offsetOf(openArea(rects));
}

function offsetOf(area) {
	if (!area) return null;
	const { canvas, left, right, top, bottom } = area;
	const centerX = (left + right) / 2;
	const centerY = (top + bottom) / 2;
	return {
		fullWidth: canvas.width,
		fullHeight: canvas.height,
		x: canvas.left + canvas.width / 2 - centerX,
		y: canvas.top + canvas.height / 2 - centerY,
		width: canvas.width,
		height: canvas.height,
	};
}

export function updateVisibleViewOffsets({ editorCam, poserCam, canvas, aspect }) {
	const offset = aspect > 0 ? offsetOf(openAreaOnPage(canvas)) : null;
	for (const camera of [editorCam, poserCam]) if (camera) {
		camera.aspect = offset?.fullWidth / offset?.fullHeight || aspect;
		offset
			? camera.setViewOffset(offset.fullWidth, offset.fullHeight, offset.x, offset.y, offset.width, offset.height)
			: camera.clearViewOffset();
		camera.updateProjectionMatrix();
	}
}
