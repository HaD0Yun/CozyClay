// The page's DOM events as the viewport session takes them (cc-view page/slots/input.rs `view.event`): the event shape
// the screen oracle records (native/kernel/tools/oracle/screen), so the page and the recorded cases feed the session the
// same way. Pure: one DOM event in, one event object out (null for an event the session does not take).
const BUTTON = ["left", "middle", "right"];

/** Modifier bits as the oracle records them: Alt 1, Ctrl 2, Meta 4, Shift 8. */
export const modifiersOf = event => (event.altKey ? 1 : 0) | (event.ctrlKey ? 2 : 0) | (event.metaKey ? 4 : 0) | (event.shiftKey ? 8 : 0);

/**
 * A key typed into a text field: FlyControls' `isTyping` and App's `onKeyDown` both leave it to the field, so the
 * session never sees it.
 */
export function typing(event) {
	const target = event.target;
	const El = globalThis.HTMLElement;
	if (!El || !(target instanceof El)) return false;
	return target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable;
}

/**
 * A pointer, wheel or key event (by its DOM type) as a viewport event. Pointers other than the mouse are left out.
 * `at` overrides the pointer's window position (a held navigation under pointer lock: the cursor stands still and the
 * movement comes as `movementX/Y`, as FlyControls reads it).
 */
export function viewEvent(event, at = null) {
	const modifiers = modifiersOf(event);
	switch (event.type) {
		case "pointerdown":
		case "pointerup":
		case "pointermove": {
			if (event.pointerType && event.pointerType !== "mouse") return null;
			const type = event.type === "pointerdown" ? "mousePressed" : event.type === "pointerup" ? "mouseReleased" : "mouseMoved";
			const button = event.type === "pointermove" && event.buttons === 0 ? "none" : BUTTON[event.button] ?? (type === "mouseMoved" ? BUTTON[[1, 4, 2].findIndex(bit => event.buttons & bit)] ?? "none" : "none");
			const out = { type, x: at ? at.x : event.clientX, y: at ? at.y : event.clientY, button, buttons: event.buttons, modifiers };
			if (type !== "mouseMoved") out.clickCount = event.detail || 1;
			return out;
		}
		case "wheel":
			return { type: "mouseWheel", x: event.clientX, y: event.clientY, deltaY: event.deltaY, modifiers };
		case "keydown":
			return typing(event) ? null : { type: "rawKeyDown", code: event.code, key: event.key, modifiers };
		case "keyup":
			// a key let go in a field still ends a held one (FlyControls' keyup has no typing guard)
			return { type: "keyUp", code: event.code, key: event.key, modifiers };
		case "blur":
			return { type: "blur" };
		default:
			return null;
	}
}

/** The playhead put on `frame` (the timeline's scrub). */
export const frameEvent = frame => ({ type: "frame", frame });

/** The page's layout changed: the rectangles around the viewport (view-page.js readSetup, readChrome). */
export const resizeEvent = (setup, chrome) => ({ type: "resize", setup, chrome });

/** The hierarchy panel selected a row (null: nothing). */
export const selectEvent = id => ({ type: "select", id: id ?? "" });
