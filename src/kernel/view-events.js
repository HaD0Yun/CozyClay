// The page's DOM events as the viewport session takes them (cc-view page/surface.rs `view.input`): the event shape the
// screen oracle records (native/kernel/tools/oracle/screen), so the page under the switch and the recorded cases feed
// the session the same way. Pure: one DOM event in, one event object out (null for an event the session does not take).
const BUTTON = ["left", "middle", "right"];

/** Modifier bits as the oracle records them: Alt 1, Ctrl 2, Meta 4, Shift 8. */
export const modifiersOf = event => (event.altKey ? 1 : 0) | (event.ctrlKey ? 2 : 0) | (event.metaKey ? 4 : 0) | (event.shiftKey ? 8 : 0);

/** A pointer, wheel or key event (by its DOM type) as a viewport event. Pointers other than the mouse are left out. */
export function viewEvent(event) {
	const modifiers = modifiersOf(event);
	switch (event.type) {
		case "pointerdown":
		case "pointerup":
		case "pointermove": {
			if (event.pointerType && event.pointerType !== "mouse") return null;
			const type = event.type === "pointerdown" ? "mousePressed" : event.type === "pointerup" ? "mouseReleased" : "mouseMoved";
			const button = event.type === "pointermove" && event.buttons === 0 ? "none" : BUTTON[event.button] ?? (type === "mouseMoved" ? BUTTON[[1, 4, 2].findIndex(bit => event.buttons & bit)] ?? "none" : "none");
			const out = { type, x: event.clientX, y: event.clientY, button, buttons: event.buttons, modifiers };
			if (type !== "mouseMoved") out.clickCount = event.detail || 1;
			return out;
		}
		case "wheel":
			return { type: "mouseWheel", x: event.clientX, y: event.clientY, deltaY: event.deltaY, modifiers };
		case "keydown":
			return { type: "rawKeyDown", code: event.code, key: event.key, modifiers };
		case "keyup":
			return { type: "keyUp", code: event.code, key: event.key, modifiers };
		default:
			return null;
	}
}

/** The playhead put on `frame` (the timeline's scrub). */
export const frameEvent = frame => ({ type: "frame", frame });
