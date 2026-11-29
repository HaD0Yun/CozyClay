// Where a hint goes beside the control it is about (#1431): under it, centred, and kept inside the window; above it
// when there is no room below (the timeline and the agent composer sit at the bottom of the screen).
const GAP = 8, MARGIN = 8;

/** `{ left, top, side }` in viewport px for a `size` box next to `rect` (a DOMRect) inside `view`. */
export function placeNear(rect, size, view) {
	const width = Math.max(0, size?.width ?? 0), height = Math.max(0, size?.height ?? 0);
	const centre = rect.left + rect.width / 2;
	const left = Math.round(Math.min(Math.max(MARGIN, centre - width / 2), Math.max(MARGIN, view.width - width - MARGIN)));
	const below = rect.bottom + GAP;
	if (below + height <= view.height - MARGIN || rect.top - GAP - height < MARGIN) return { left, top: Math.round(below), side: "below" };
	return { left, top: Math.round(rect.top - GAP - height), side: "above" };
}
