// The first step (#1443): on a first open that gets no camera tutorial (a local `npx cozyclay` or checkout, guest-start.js),
// one small card beside the figure offers three real actions: orbit, pose it, ask the agent. The first one taken, or
// the close button, ends it for good. It replaces nothing: the four-step checklist #1131 stopped opening stays off.
//
// Why a card and not the old guide: the guide was a panel of four instructions with "I did this" buttons to press,
// a checklist about the Studio rather than a door into it. The card is one line per action, each one does the
// action itself (or is the action, for orbit), and it never asks to be marked done.

export const FIRST_STEP_KEY = "cozyclay.first-step.v1";
// guide:step's `step` for mode "first_step": which action ended the card.
export const FIRST_STEP_ACTIONS = Object.freeze({ orbit: 1, pose: 2, agent: 3 });
const ORBIT_MIN_PX = 6;

export function firstStepDone(storage = globalThis.localStorage) {
	try {
		return storage?.getItem(FIRST_STEP_KEY) === "done";
	} catch {
		return false;
	}
}

export function markFirstStepDone(storage = globalThis.localStorage) {
	try { storage?.setItem(FIRST_STEP_KEY, "done"); } catch { /* without the mark it ends with the first open anyway */ }
}

/** Shown on a first open, not a guest's (the camera tutorial is theirs), once per browser, with a figure to point at. */
export function shouldShowFirstStep({ firstOpen, guest, done, castCount }) {
	return Boolean(firstOpen) && !guest && !done && castCount > 0;
}

/** A primary-button drag on the 3D view far enough to be an orbit, not a click. */
export function isOrbitDrag(start, point) {
	return Boolean(start) && Math.hypot(point.x - start.x, point.y - start.y) >= ORBIT_MIN_PX;
}

/** Where the card goes: right of the figure, which stands at the centre of the open viewport (between the columns,
 * above the dock), at about chest height; clamped inside that area. */
export function firstStepSpot(area, card) {
	const centre = (area.left + area.right) / 2;
	const left = Math.min(Math.max(area.left + 12, centre + 110), area.right - card.width - 12);
	const top = Math.min(Math.max(area.top + 12, area.top + (area.bottom - area.top) * 0.4), area.bottom - card.height - 12);
	return { left: Math.round(left), top: Math.round(top) };
}
