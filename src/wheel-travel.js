// What a wheel or two fingers on a trackpad mean for a number: how far, which way, and in how many steps.

const NOTCH_PIXELS = 30; // the least that a system scrolls for one notch

/** Whether these events come in notches: a mouse wheel's. A Mac hands out pixels for either device. */
export function isNotch({ deltaMode, deltaY, wheelDeltaY = 0 }, mac) {
	if (deltaMode !== 0) return true;
	const ticks = Math.abs(wheelDeltaY), pixels = Math.abs(deltaY);
	// A trackpad's old-style delta is three times its pixels, whatever they are; a notch is 120 of whatever a notch scrolls.
	return !mac && pixels >= NOTCH_PIXELS && ticks >= 120 && ticks % 120 === 0 && Math.abs(ticks - 3 * pixels) > 1;
}

/**
 * +1 where this event raises a value, -1 where it lowers it, 0 for a sideways one. Fingers that go up raise it, as a wheel
 * turned away does. A trackpad moves the page with the fingers, so there "up" scrolls down; a notched wheel is the other
 * way about. Safari says which it is.
 */
export function wheelDirection(event, mac) {
	const { deltaX = 0, deltaY = 0 } = event;
	// A Mac turns the wheel sideways while Shift is held.
	const delta = event.shiftKey && !deltaY ? deltaX : Math.abs(deltaX) > Math.abs(deltaY) ? 0 : deltaY;
	const withFingers = event.webkitDirectionInvertedFromDevice ?? !isNotch(event, mac);
	return Math.sign(delta) * (withFingers ? 1 : -1);
}

const COAST_PEAK = 12, COAST_EVENTS = 5, COAST_SHARE = 0.6;

/** Tells the fingers from what a trackpad adds after they have left: a long even fade from a fast swipe. */
export function createCoast() {
	let last = 0, peak = 0, fading = 0, coasting = false;
	return (size) => {
		if (size > last * 1.25 + 1) {
			fading = 0;
			coasting = false;
			peak = size;
		} else fading++;
		peak = Math.max(peak, size);
		last = size;
		if (fading >= COAST_EVENTS && peak >= COAST_PEAK && size <= peak * COAST_SHARE) coasting = true;
		return coasting;
	};
}

/** Pixels of travel for one step, so that the whole of a range is one or two swipes: `steps` is how many steps it has. */
export const pixelsPerStep = (steps) => Math.max(2.5, Math.min(24, 800 / Math.max(1, steps)));

const FINE = 4; // Shift: this much more travel for the same step

/** Adds travel up and hands it out in whole steps. */
export function createStepper(perStep) {
	let rest = 0;
	return {
		travel(pixels, fine = false) {
			rest += pixels / (perStep * (fine ? FINE : 1));
			const steps = Math.trunc(rest + Math.sign(rest) * 1e-9);
			rest -= steps;
			return steps || 0;
		},
	};
}
