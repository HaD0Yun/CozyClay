import { RENDER_DIRTY_EVENT } from "../render-scheduler.js";

// An agent that saved a revision waits for its picture. The editor's own view of the new stage comes after that
// picture, not before it: both draw on one thread. Only who waits for that very revision holds the view, and no longer
// than the caller waits for an answer: a load that never ends must not leave a person with a still view.
// A closer look often follows its answer at once. The view stays back a moment longer, so as not to start in between.
const LONGEST_MS = 12000, NEXT_MS = 250, waiting = new Map();
let held = null, timer;

function release() {
	if (held === null) return;
	held = null;
	clearTimeout(timer);
	window.dispatchEvent(new Event(RENDER_DIRTY_EVENT));
}

function holdFor(ms) {
	clearTimeout(timer);
	timer = setTimeout(release, ms);
}

/** Someone waits for a picture of this revision. A moment after the answer the wait ends, unless the next one asks. */
export function awaitPicture(revision) {
	waiting.set(revision, (waiting.get(revision) ?? 0) + 1);
	if (held === revision) holdFor(LONGEST_MS);
	let open = true;
	return () => {
		if (!open) return;
		open = false;
		const left = waiting.get(revision) - 1;
		if (left) { waiting.set(revision, left); return; }
		waiting.delete(revision);
		if (held === revision) holdFor(NEXT_MS);
	};
}
/** Called when the stage of a revision is about to be mounted: from here its view waits, if a picture of it is asked for. */
export function pictureFirst(revision) {
	release();
	if (!waiting.has(revision)) return;
	held = revision;
	holdFor(LONGEST_MS);
}
export const viewWaits = () => held !== null;
