// The lens a shot's camera plays with, set from the Shot Camera card or the viewport bar (shots.js setLens). A shot's
// camera keys and its rail each carry a lens of their own, which win over the stage's lens when the frame is sampled
// (sample-at.js), so a lens change that only set the stage's lens left the shot's picture as it was.
import { updateCameraBlock } from "./camera-block.js";

/**
 * The shot with its lens set to `fovDeg` (`focalMm` for a rail). A key on the playhead's frame takes the lens alone
 * (a lens change animated from key to key stays one); otherwise every key does, so the whole shot plays the new lens.
 */
export function shotWithLens(shot, frame, fovDeg, focalMm) {
	if (!shot) return shot;
	const keys = shot.cameraKeys ?? [];
	const onFrame = keys.some((key) => key.frame === frame);
	const cameraKeys = keys.map((key) => (onFrame && key.frame !== frame ? key : { ...key, framing: { ...key.framing, fovDeg } }));
	const camera = shot.camera?.cameraRail ? updateCameraBlock(shot.camera, { focalMm }) : shot.camera;
	return { ...shot, cameraKeys, camera };
}
