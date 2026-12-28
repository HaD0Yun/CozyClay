import { toggleViewportTool, viewportTools } from "../viewport-tools.js";

/** One tool at a time: a press on another tool puts the pencil down. True when that is all it does, because the tool
 * under the pencil is the one that was pressed. */
export function leavePencil(alreadyPicked) {
	if (!viewportTools().annotate) return false;
	toggleViewportTool("annotate");
	return alreadyPicked;
}
