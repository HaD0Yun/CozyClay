import { useEffectEvent, useLayoutEffect } from "react";
import { Box3, Vector3 } from "three";
import { bodyScale } from "../lowvis/studio/figure.js";
import { placementOf } from "../motion/placement-keys.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { openStageRect } from "./open-stage.js";

/** The middle of the body on screen and how far it reaches from there. */
function bodyMiddle(subject) {
	if (subject.figure) {
		const box = new Box3().setFromObject(subject.figure.figure);
		return { middle: box.getCenter(new Vector3()), reach: (box.max.y - box.min.y) / 2 };
	}
	const at = placementOf(subject, subject.ikEdits?.keys, playbackFrame()), size = bodyScale(subject);
	return { middle: new Vector3(at.x, (subject.y ?? 0) + 0.95 * size, at.z), reach: 0.95 * size };
}

function shows(camera, point) {
	const open = openStageRect();
	if (!camera || !open) return true;
	camera.updateMatrixWorld(true);
	const { x, y, z } = point.clone().project(camera), { canvas } = open;
	const at = { x: canvas.left + (1 + x) / 2 * canvas.width, y: canvas.top + (1 - y) / 2 * canvas.height };
	return z < 1 && at.x > open.left && at.x < open.right && at.y > open.top && at.y < open.bottom;
}

/** Posing goes on in the view one has: it only turns to the body when that is out of sight. Returns the way to frame it. */
export function usePoseView(view, subject) {
	const { ikMode, editorCamRef, frameWorldTarget, setTlPlaying } = view;
	const frameBody = () => { const { middle, reach } = bodyMiddle(subject); frameWorldTarget(middle, reach); };
	const enter = useEffectEvent(() => {
		setTlPlaying(false);
		if (subject.id && !shows(editorCamRef.current, bodyMiddle(subject).middle)) frameBody();
	});
	useLayoutEffect(() => { if (ikMode) enter(); }, [ikMode, subject.id]);
	return frameBody;
}
