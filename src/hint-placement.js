// Where a hint goes beside the control it is about (#1431, #1435): under it, centred, and kept inside the window; above
// it when there is no room below (the timeline and the agent composer sit at the bottom of the screen); left of it when
// the control sits in the right-hand part of the window (the viewport's tool column), so the hint does not cover the
// tools under it.
const GAP = 8, MARGIN = 8, RIGHT_SIDE = 0.6;

const clamp = (value, low, high) => Math.round(Math.min(Math.max(low, value), Math.max(low, high)));

/** `{ left, top, side }` in viewport px for a `size` box next to `rect` (a DOMRect) inside `view`. */
export function placeNear(rect, size, view) {
	const width = Math.max(0, size?.width ?? 0), height = Math.max(0, size?.height ?? 0);
	const left = clamp(rect.left + rect.width / 2 - width / 2, MARGIN, view.width - width - MARGIN);
	const below = rect.bottom + GAP;
	const roomBelow = below + height <= view.height - MARGIN, roomAbove = rect.top - GAP - height >= MARGIN;
	if (!roomBelow && roomAbove) return { left, top: Math.round(rect.top - GAP - height), side: "above" };
	const beside = rect.left - GAP - width;
	if (rect.left > view.width * RIGHT_SIDE && beside >= MARGIN) {
		return { left: Math.round(beside), top: clamp(rect.top + rect.height / 2 - height / 2, MARGIN, view.height - height - MARGIN), side: "left" };
	}
	return { left, top: Math.round(below), side: "below" };
}
