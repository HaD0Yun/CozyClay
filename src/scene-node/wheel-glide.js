// A wheel comes in notches; a view that jumps with each of them looks as if it dropped frames. The notches are added
// up here and handed out over the frames that follow, most of it at once and the rest easing out.
const EASE = 0.06; // seconds in which about two thirds of what is left is travelled
const LONGEST_FRAME = 0.05; // a page draws on demand, so the first frame's clock can hold the whole pause before it

/** `least`: what is left below this is travelled at once, so the glide ends. */
export function createWheelGlide(least) {
	let left = 0;
	return {
		push(amount) { left += amount; },
		stop() { left = 0; },
		moving: () => left !== 0,
		/** This frame's share. */
		step(seconds) {
			const share = Math.abs(left) <= least ? left : left * (1 - Math.exp(-Math.min(seconds, LONGEST_FRAME) / EASE));
			left -= share;
			return share;
		},
	};
}

/**
 * This frame's share of a glide along `direction`; true while the camera moves. The renderer draws a gliding view the
 * way it draws a held drag, and one whole frame once it stands (dualview.jsx reads userData.gliding).
 */
export function glideCamera(camera, glide, seconds, direction, invalidate) {
	if (camera.userData.gliding) invalidate();
	camera.userData.gliding = glide.moving();
	if (camera.userData.gliding) camera.position.addScaledVector(direction, glide.step(seconds));
	return camera.userData.gliding;
}
