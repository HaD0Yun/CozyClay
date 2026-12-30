import { RENDER_DIRTY_EVENT } from "../render-scheduler.js";

// An agent that saved a revision waits for its picture. The editor's own view of the new stage comes after that
// picture, not before it: both draw on one thread.
let asked = 0, held = false;

/** Someone waits for a picture. The answer ends the wait. */
export function awaitPicture() {
	asked++;
	let waiting = true;
	return () => {
		if (!waiting) return;
		waiting = false;
		if (--asked || !held) return;
		held = false;
		window.dispatchEvent(new Event(RENDER_DIRTY_EVENT));
	};
}
/** Called when a new stage is about to be mounted: from here its view waits, if a picture is asked for. */
export function pictureFirst() { held = asked > 0; }
export const viewWaits = () => held;
