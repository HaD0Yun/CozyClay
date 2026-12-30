import { RENDER_DIRTY_EVENT } from "../render-scheduler.js";

// An agent that saved a revision waits for its picture. The editor's own view of the new stage comes after that
// picture, not before it: both draw on one thread. Only who waits for that very revision holds the view, and no longer
// than the caller waits for an answer: a load that never ends must not leave a person with a still view.
const LONGEST_MS = 12000, waiting = new Map();
let held = null, timer;

function release() {
	if (held === null) return;
	held = null;
	clearTimeout(timer);
	window.dispatchEvent(new Event(RENDER_DIRTY_EVENT));
}

/** Someone waits for a picture of this revision. The answer ends the wait. */
export function awaitPicture(revision) {
	waiting.set(revision, (waiting.get(revision) ?? 0) + 1);
	let open = true;
	return () => {
		if (!open) return;
		open = false;
		const left = waiting.get(revision) - 1;
		if (left) { waiting.set(revision, left); return; }
		waiting.delete(revision);
		if (held === revision) release();
	};
}
/** Called when the stage of a revision is about to be mounted: from here its view waits, if a picture of it is asked for. */
export function pictureFirst(revision) {
	release();
	if (!waiting.has(revision)) return;
	held = revision;
	timer = setTimeout(release, LONGEST_MS);
}
export const viewWaits = () => held !== null;
