// The tour's coachmark (studio-tour.jsx): the step's card pinned beside the control the step is about, an arrow
// pointing at it, and a ring on the control itself. A step names its targets in order (selector, and `absent` /
// `requires` to pick the right one for the Studio's state, as the camera tutorial's beacons did); the first one on
// screen wins, so the card walks along as the visitor works (select the shot, then Draw rail, then the top view).
// A step with no target on screen gets the same card at the top left of the stage, with no arrow, or beside the
// Top-View inset when the inset is open there.
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import "./tour-coachmark.css";

const CARD_W = 332;
const GAP = 14;
const MARGIN = 10;

const boxOf = (element) => {
	const box = element?.getBoundingClientRect();
	if (!box || box.width < 2 || box.height < 2) return null;
	if (box.right < 0 || box.bottom < 0 || box.left > window.innerWidth || box.top > window.innerHeight) return null;
	return box;
};
const firstVisible = (selector) => {
	if (!selector) return null;
	for (const element of document.querySelectorAll(selector)) {
		const box = boxOf(element);
		if (box) return box;
	}
	return null;
};

/** The first target of the list that is on screen in the Studio's present state: { box, target } or null. */
function resolve(targets) {
	for (const target of targets ?? []) {
		if (target.absent && firstVisible(target.absent)) continue;
		if (target.requires && !firstVisible(target.requires)) continue;
		const box = firstVisible(target.selector);
		if (box) return { box: { left: box.left, top: box.top, width: box.width, height: box.height }, target };
	}
	return null;
}

// a step with no target: its card sits at the stage's top left, unless the Top-View inset is there, then beside it
const INSET = ".vp-inset:not(.collapsed)";
function stageSpot() {
	const box = firstVisible(INSET);
	return box ? { box: null, avoid: { left: box.left, top: box.top, width: box.width, height: box.height } } : null;
}

const near = (a, b) => (a && b ? ["left", "top", "width", "height"].every((key) => Math.abs(a[key] - b[key]) < 0.5) : a === b);
const same = (a, b) => a === b || (Boolean(a) && Boolean(b) && a.target === b.target && near(a.box, b.box) && near(a.avoid, b.avoid));

/** The resolved target, followed while the step is up (panels move, the camera bar mounts later). */
export function useTarget(targets) {
	const [found, setFound] = useState(null);
	useEffect(() => {
		const read = () => setFound((previous) => { const next = resolve(targets) ?? stageSpot(); return same(previous, next) ? previous : next; });
		read();
		const timer = setInterval(read, 200);
		window.addEventListener("resize", read);
		return () => { clearInterval(timer); window.removeEventListener("resize", read); };
	}, [targets]);
	return found;
}

/** Where the card goes beside `box`: the target's side, or the roomiest one; the arrow aims at the target's middle. */
function placeCard(box, side, height) {
	const room = { right: window.innerWidth - box.left - box.width, left: box.left, bottom: window.innerHeight - box.top - box.height, top: box.top };
	const fits = (where) => (where === "left" || where === "right" ? room[where] >= CARD_W + GAP + MARGIN : room[where] >= height + GAP + MARGIN);
	const where = side && fits(side) ? side : ["right", "left", "bottom", "top"].find(fits) ?? "bottom";
	const midX = box.left + box.width / 2, midY = box.top + box.height / 2;
	const clampX = (x) => Math.min(Math.max(x, MARGIN), window.innerWidth - CARD_W - MARGIN);
	const clampY = (y) => Math.min(Math.max(y, MARGIN), window.innerHeight - height - MARGIN);
	const left = where === "right" ? box.left + box.width + GAP : where === "left" ? box.left - GAP - CARD_W : clampX(midX - CARD_W / 2);
	const top = where === "bottom" ? box.top + box.height + GAP : where === "top" ? box.top - GAP - height : clampY(midY - height / 2);
	const arrow = where === "left" || where === "right" ? Math.min(Math.max(midY - top, 18), height - 18) : Math.min(Math.max(midX - left, 18), CARD_W - 18);
	return { where, left, top, arrow };
}

/**
 * The card: pinned to `found` (from useTarget) with an arrow and a ring on the control, or, with nothing found,
 * laid into `host` (the viewport pane) at its top left. side: the preferred side of the target.
 */
export default function Coachmark({ found, side, host, children, stepKey }) {
	const [height, setHeight] = useState(180);
	const measure = (node) => { if (node && Math.abs(node.offsetHeight - height) > 1) setHeight(node.offsetHeight); };
	if (found?.avoid) {
		// beside the Top-View inset (to its right, top-aligned), or under it when the right has no room
		const { avoid } = found, right = avoid.left + avoid.width + GAP;
		const roomRight = right + CARD_W + MARGIN <= window.innerWidth;
		const spot = roomRight ? { left: right, top: avoid.top } : { left: avoid.left, top: avoid.top + avoid.height + GAP };
		return createPortal(<aside ref={measure} className="tour-card tour-card-pinned" data-step={stepKey} data-side="none" style={spot}>{children}</aside>, document.body);
	}
	if (!found?.box) {
		if (!host) return null;
		return createPortal(<aside ref={measure} className="tour-card tour-card-stage" data-step={stepKey}>{children}</aside>, host);
	}
	const { box } = found, spot = placeCard(box, side ?? found.target.side, height);
	return createPortal(
		<>
			<div className="tour-ring" style={{ left: box.left - 4, top: box.top - 4, width: box.width + 8, height: box.height + 8 }} aria-hidden="true" />
			<aside ref={measure} className="tour-card tour-card-pinned" data-step={stepKey} data-side={spot.where} style={{ left: spot.left, top: spot.top, "--tour-arrow": `${spot.arrow}px` }}>
				<i className="tour-card-arrow" aria-hidden="true" />
				{children}
			</aside>
		</>,
		document.body,
	);
}
