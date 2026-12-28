import { Color, MathUtils } from "three";

// The shot camera's picture in its own measure: the edges are at 1 and its plane at depth 1, the eye is at 0.
const CORNERS = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
/** Where the sight leaves the lens. */
const LENS = 0.08;

export const BORDER = [...CORNERS, CORNERS[0]].map(([x, y]) => [x, y, -1]);

/**
 * From the picture's own measure to the camera's space: its size at `reach` metres by the lens and the ratio. A shifted
 * lens slides the picture across its own plane, the same crop as applyCameraOptics.
 */
export function pictureMatrix(target, fov, aspect, optics, reach) {
	const high = Math.tan(MathUtils.degToRad(fov) / 2) * reach, wide = high * aspect;
	const across = 2 * (optics?.shiftX ?? 0) * wide, up = 2 * (optics?.shiftY ?? 0) * high;
	return target.set(wide, 0, across, 0, 0, high, up, 0, 0, 0, reach, 0, 0, 0, 0, 1);
}

/** The small triangle over the side of the picture that is up. */
export function upMark(aspect) {
	const across = 0.055 / aspect;
	return new Float32Array([-across, 1.06, -1, across, 1.06, -1, 0, 1.125, -1]);
}

/** The four lines from the lens to the corners, fading on the way out. */
export function sightLines(color) {
	const { r, g, b } = new Color(color);
	return {
		points: CORNERS.flatMap(([x, y]) => [[x * LENS, y * LENS, -LENS], [x, y, -1]]),
		colors: CORNERS.flatMap(() => [[r, g, b, 0.7], [r, g, b, 0.25]]),
	};
}
