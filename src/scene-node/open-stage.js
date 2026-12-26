import { openAreaOnPage } from "../viewport-visible-rect.js";

/** The part of the big view that no panel, sheet or timeline lies over, in window pixels. */
export function openStageRect() {
	const canvas = document.querySelector(".vp-main")?.getBoundingClientRect();
	return canvas?.width >= 2 && canvas.height >= 2 ? openAreaOnPage(canvas) : null;
}

/** How far the camera stands to show this much, in metres each way from the middle, inside the open part. */
export function distanceToShow(camera, halfHeight, halfWidth, open) {
	const tanHalf = Math.tan(camera.fov * Math.PI / 360);
	const canvasW = open?.canvas.width ?? window.innerWidth, canvasH = open?.canvas.height ?? window.innerHeight;
	const aspect = canvasW > 0 && canvasH > 0 ? canvasW / canvasH : (camera.aspect || 1);
	return Math.max((halfHeight / tanHalf) * (canvasH / (0.72 * (open?.height ?? canvasH))), (halfWidth / (tanHalf * aspect)) * (canvasW / (0.72 * (open?.width ?? canvasW))));
}
