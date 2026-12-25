// The lens a shot's camera plays with, set from the Shot Camera card or the viewport bar (shots.js setLens). A shot's
// camera keys and its rail each carry a lens of their own, which win over the stage's lens when the frame is sampled
// (sample-at.js), so a lens change that only set the stage's lens left the shot's picture as it was.
import { updateCameraBlock } from "./camera-block.js";
import { sameJson } from "./same-json.js";

/** Whether an edit at `frame` is for the key there alone: in a shot that already changes, or on a later key of one that
 * does not yet. On the first key of a shot that stands still, or between keys, the edit is for the whole shot. */
export function keyTakesEdit(keys, frame, valueOf) {
	const at = keys.findIndex((key) => key.frame === frame);
	return at > 0 || (at === 0 && keys.some((key) => !sameJson(valueOf(key), valueOf(keys[0]))));
}

/**
 * The shot with its lens set to `fovDeg` (`focalMm` for a rail). The key under the playhead takes it alone where the
 * lens changes from key to key, or starts to at a later key; otherwise the whole shot plays the new lens.
 */
export function shotWithLens(shot, frame, fovDeg, focalMm) {
	if (!shot) return shot;
	const keys = shot.cameraKeys ?? [];
	const onFrame = keyTakesEdit(keys, frame, (key) => key.framing.fovDeg);
	const cameraKeys = keys.map((key) => (onFrame && key.frame !== frame ? key : { ...key, framing: { ...key.framing, fovDeg } }));
	const camera = shot.camera?.cameraRail || shot.camera?.mode === "follow" ? updateCameraBlock(shot.camera, { focalMm }) : shot.camera;
	return { ...shot, cameraKeys, camera };
}
