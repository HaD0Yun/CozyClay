import { openAreaOnPage } from "../viewport-visible-rect.js";

export function editorAspect(camera, pane) {
	const area = pane?.getBoundingClientRect(), open = openAreaOnPage(area);
	return open && area.height > 0 ? open.width / area.height : camera.aspect;
}
