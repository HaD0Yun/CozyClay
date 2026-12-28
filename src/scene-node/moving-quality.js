// A frame this late after the last one, in ms, is one the machine could not keep up with (under about 35 a second).
const LATE = 28;
const LATE_FRAMES = 4;
// How long a machine that fell behind starts its camera moves with fewer pixels before it is tried again.
const REST = 20000;

/**
 * How fine the view is drawn while its camera moves. It keeps every pixel of the screen as long as the machine keeps
 * up; after a few late frames the rest of the move is drawn at one pixel per CSS pixel, and the first still frame is
 * whole again. A page draws only on demand, so the time between draws says nothing: what counts is how long after a
 * draw the browser is ready for the next one.
 */
export function createMovingQuality(gl, { now = () => performance.now(), next = (done) => requestAnimationFrame(done) } = {}) {
	let base = null, late = 0, slowUntil = -Infinity;
	const drop = () => {
		base = gl.getPixelRatio();
		if (base > 1) gl.setPixelRatio(1);
	};
	/** Call before a frame is drawn. Answers whether to draw all of it. */
	return function frame(moving) {
		if (!moving) {
			if (base !== null) gl.setPixelRatio(base);
			base = null;
			late = 0;
			return true;
		}
		if (base !== null) return false;
		if (now() < slowUntil) {
			drop();
			return false;
		}
		const drawn = now();
		next(() => {
			late = now() - drawn > LATE ? late + 1 : 0;
			if (late >= LATE_FRAMES) slowUntil = now() + REST;
		});
		return true;
	};
}
