// Two fingers up or down on a trackpad, or a wheel, over a number change it: a field, a slider or its readout, and any
// control marked `data-wheel-steps` (the steps its range has), which hears a "wheelsteps" event with the steps to take.
//
// A panel full of numbers must still scroll. What a gesture does is settled when it starts and stays so to its end:
//   - it starts over a number: that number, also when the pointer drifts off it
//   - it starts anywhere else: the page, also when a number comes to lie under the pointer
//   - after the page has scrolled, a number that came to lie under a pointer that has not moved is not meant either
import { createCoast, createStepper, isNotch, pixelsPerStep, wheelDirection } from "./wheel-travel.js";

const NATIVE = "input[type=number], input[type=range]";
const GAP_MS = 400; // a pause this long ends the gesture, and with it the undo step
const LATE_MS = 60; // a timer this late says that the page stood still
const PAGE_GAP_MS = 160;
const FIELD_STEPS = 50; // a typed field has no range worth the name
const STILL = 3; // pixels a resting hand may stray

function controlAt(target) {
	const own = target?.closest?.(`[data-wheel-steps], ${NATIVE}`);
	if (own) return own;
	// The number written beside a slider is the slider's.
	let around = target?.closest?.("output, .val")?.parentElement;
	for (let i = 0; around && i < 3; i++, around = around.parentElement) {
		const found = around.querySelectorAll(NATIVE);
		if (found.length) return found.length === 1 ? found[0] : null;
	}
	return null;
}

const usable = (control) => !control.disabled && !control.readOnly && control.getAttribute("aria-disabled") !== "true";

function stepsOf(control) {
	if (control.dataset.wheelSteps) return Number(control.dataset.wheelSteps);
	return control.type === "range" ? (Number(control.max || 100) - Number(control.min || 0)) / (Number(control.step) || 1) : FIELD_STEPS;
}

function scrollsPage(control) {
	for (let at = control.parentElement; at; at = at.parentElement) {
		if (at.scrollHeight > at.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(at).overflowY)) return true;
	}
	return false;
}

/** stepUp and stepDown change the DOM value behind React's back, so the "input" event reaches onChange as typing does. */
function take(control, steps) {
	if (control.dataset.wheelSteps) {
		control.dispatchEvent(new CustomEvent("wheelsteps", { detail: { steps } }));
		return;
	}
	const before = control.value;
	if (steps > 0) control.stepUp(steps);
	else control.stepDown(-steps);
	if (control.value !== before) control.dispatchEvent(new Event("input", { bubbles: true }));
}

/** `begin`, `end` and `cancel` hold the document's gesture, so a whole swipe is one undo step. */
export function installWheelNumber({ begin, end, cancel }, win = globalThis.window) {
	const mac = /Mac|iP(hone|ad)/.test(win.navigator.platform);
	let gesture = null, timer = 0, frame = 0, page = null;
	function hush() {
		clearTimeout(timer);
		win.cancelAnimationFrame(frame);
	}
	const drawn = (then) => {
		frame = win.requestAnimationFrame(() => { frame = win.requestAnimationFrame(() => then()); });
	};
	// The pause counts from when the page has drawn the step: a slow picture is not a hand that rests. Nor is a page that
	// stood still. What the fingers did meanwhile may come in after the late timer, so the pause is then waited for again.
	function awaitPause(again = 3) {
		hush();
		drawn(() => {
			const due = win.performance.now() + GAP_MS;
			timer = setTimeout(() => {
				if (again && win.performance.now() - due > LATE_MS) awaitPause(again - 1);
				else drawn(finish);
			}, GAP_MS);
		});
	}
	function finish(how = end) {
		hush();
		const { control, changed } = gesture ?? {};
		gesture = null;
		if (!changed) return;
		// The field ends its own edit as it does when a drag, a key or the focus leaves it.
		if (how === end && control.isConnected && !control.dataset.wheelSteps) {
			control.dispatchEvent(new KeyboardEvent("keyup", { bubbles: true }));
			control.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
		}
		how();
	}
	function start(event) {
		const control = controlAt(event.target);
		if (!control || !usable(control) || !wheelDirection(event, mac)) return null;
		const at = { x: event.clientX, y: event.clientY };
		if (page && Math.hypot(at.x - page.x, at.y - page.y) <= STILL && scrollsPage(control)) return null;
		return { control, coast: createCoast(), stepper: createStepper(pixelsPerStep(stepsOf(control))), changed: false };
	}
	function onWheel(event) {
		if (event.ctrlKey) return; // a pinch
		const now = event.timeStamp;
		if (!gesture) {
			if (page && now - page.time < PAGE_GAP_MS) { page = { ...page, time: now }; return; }
			gesture = start(event);
			if (!gesture) { page = { x: event.clientX, y: event.clientY, time: now }; return; }
			page = null;
		}
		event.preventDefault();
		event.stopPropagation();
		awaitPause();
		const { control, coast, stepper } = gesture;
		if (gesture.over || !control.isConnected || !usable(control)) return;
		const direction = wheelDirection(event, mac), size = Math.abs(event.deltaY || event.deltaX);
		if (!direction) return;
		let steps;
		if (isNotch(event, mac)) steps = direction * Math.max(1, Math.round(stepsOf(control) / 50));
		else steps = coast(size) ? 0 : stepper.travel(direction * size, event.shiftKey);
		if (!steps) return;
		if (!gesture.changed) begin();
		gesture.changed = true;
		take(control, steps);
	}
	// Escape gives the swipe up, and the rest of it does nothing. Any other key or a press comes after it.
	function onKey(event) {
		if (!gesture?.changed) return;
		if (event.key !== "Escape") { finish(); return; }
		event.preventDefault();
		event.stopImmediatePropagation();
		cancel();
		Object.assign(gesture, { changed: false, over: true });
		awaitPause(); // putting it back takes time too, and the rest of the swipe waits behind it
	}
	const onPress = () => finish();
	const listeners = [["wheel", onWheel, { capture: true, passive: false }], ["keydown", onKey, true], ["pointerdown", onPress, true], ["blur", onPress, false]];
	for (const [type, listener, options] of listeners) win.addEventListener(type, listener, options);
	return () => {
		finish();
		for (const [type, listener, options] of listeners) win.removeEventListener(type, listener, options);
	};
}
