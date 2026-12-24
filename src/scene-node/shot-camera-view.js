import { Color, MathUtils } from "three";

// The shot camera's picture in its own measure: the edges are at 1 and its plane at depth 1, the eye is at 0.
const CORNERS = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
/** Where the sight leaves the hood of the lens, and how far past the frame a picked camera shows it go on. */
const LENS = 0.1, BEYOND = 2.6;
/** The length of a corner mark and an arm of the centre mark, by the half height of the picture. */
const CORNER = 0.17, CENTRE = 0.045;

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

/** The two strokes at every corner, as long across as they are down in a picture of this ratio. */
export function cornerMarks(aspect) {
	return CORNERS.flatMap(([x, y]) => [
		[x * (1 - CORNER / aspect), y, -1], [x, y, -1],
		[x, y, -1], [x, y * (1 - CORNER), -1],
	]);
}

export function centreMark(aspect) {
	const across = CENTRE / aspect;
	return [[-across, 0, -1], [across, 0, -1], [0, -CENTRE, -1], [0, CENTRE, -1]];
}

/** The small triangle over the side of the picture that is up. */
export function upMark(aspect) {
	const across = 0.055 / aspect;
	return new Float32Array([-across, 1.06, -1, across, 1.06, -1, 0, 1.125, -1]);
}

/** The four lines from the lens to the corners, fading on the way out; a picked camera's go on past its frame. */
export function sightLines(color, picked) {
	const { r, g, b } = new Color(color), points = [], colors = [];
	const stroke = (corner, from, to, alphaFrom, alphaTo) => {
		for (const [depth, alpha] of [[from, alphaFrom], [to, alphaTo]]) {
			points.push([corner[0] * depth, corner[1] * depth, -depth]);
			colors.push([r, g, b, alpha]);
		}
	};
	for (const corner of CORNERS) {
		stroke(corner, LENS, 1, 0.85, 0.4);
		if (picked) stroke(corner, 1, BEYOND, 0.4, 0);
	}
	return { points, colors };
}
