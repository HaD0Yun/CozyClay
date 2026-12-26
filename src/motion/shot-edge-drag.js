const frameAt = ({ left, width, displayFrameCount }, clientX) => Math.round(((clientX - left) / Math.max(1, width)) * Math.max(0, displayFrameCount - 1));

/** A drag of one edge of a shot: the edge keeps the spot it was grabbed at under the pointer, and stops at the shot beside it. */
export function beginEdgeDrag(shots, index, edge, lane, clientX, frameCount) {
	const shot = shots[index];
	return { shotId: shot.id, edge, ...lane, grab: frameAt(lane, clientX) - (edge === "start" ? shot.startFrame : shot.endFrame),
		min: (shots[index - 1]?.endFrame ?? -1) + 1, max: (shots[index + 1]?.startFrame ?? frameCount) - 1 };
}

export const edgeDragFrame = (drag, clientX) => Math.max(drag.min, Math.min(drag.max, frameAt(drag, clientX) - drag.grab));
