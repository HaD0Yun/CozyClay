/** The part of the big view that no panel, sheet or timeline lies over, in window pixels. */
export function openStageRect() {
	const rectOf = s => document.querySelector(s)?.getBoundingClientRect();
	const canvas = rectOf(".vp-main");
	if (!canvas || canvas.width < 2 || canvas.height < 2) return null;
	const shown = r => Boolean(r && r.width > 0 && r.height > 0), edge = (r, k, f) => shown(r) ? r[k] : f;
	const topbar = rectOf(".topbar"), leftCol = rectOf(".studio-left-column"), rightCol = rectOf(".studio-right-column"), dock = rectOf(".studio-dock-slot");
	const top = Math.max(canvas.top, edge(topbar, "bottom", canvas.top));
	const sheet = r => shown(r) && r.width > canvas.width * 0.5 && r.top > top;
	const left = Math.max(canvas.left, !sheet(leftCol) ? edge(leftCol, "right", canvas.left) : canvas.left);
	const right = Math.min(canvas.right, !sheet(rightCol) ? edge(rightCol, "left", canvas.right) : canvas.right);
	const bottom = Math.min(canvas.bottom, edge(dock, "top", canvas.bottom), sheet(leftCol) ? leftCol.top : Infinity, sheet(rightCol) ? rightCol.top : Infinity);
	return right - left >= 50 && bottom - top >= 50 ? { left, top, right, bottom, width: right - left, height: bottom - top, canvas } : null;
}

/** How far the camera stands to show this much, in metres each way from the middle, inside the open part. */
export function distanceToShow(camera, halfHeight, halfWidth, open) {
	const tanHalf = Math.tan(camera.fov * Math.PI / 360);
	const canvasW = open?.canvas.width ?? window.innerWidth, canvasH = open?.canvas.height ?? window.innerHeight;
	const aspect = canvasW > 0 && canvasH > 0 ? canvasW / canvasH : (camera.aspect || 1);
	return Math.max((halfHeight / tanHalf) * (canvasH / (0.72 * (open?.height ?? canvasH))), (halfWidth / (tanHalf * aspect)) * (canvasW / (0.72 * (open?.width ?? canvasW))));
}
