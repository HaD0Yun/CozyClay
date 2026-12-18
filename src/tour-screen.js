// Where things in the scene are on the page, for the tour's marks over the viewport (tour-object-cue.jsx,
// tour-rail-dots.jsx): world points projected with the scene view's camera into the viewport pane by the kernel,
// followed while a step is up (the visitor keeps moving the view).
import { useEffect, useRef, useState } from "react";
import { screenRect as projected } from "./kernel/studio-kernel.js";

/** World points ({ x, y, z }) on the page: the rectangle around them in page pixels, or null when any is behind the
 *  camera, all are off the viewport, or the viewport looks through a shot camera (the projection: cc-view
 *  page/tour_screen.rs). */
function screenRect(shell, points) {
	const camera = shell?.editorCamRef?.current, pane = shell?.mainPaneRef?.current;
	if (!camera || !pane || shell?.lookThroughShot || !points?.length) return null;
	return projected(camera, pane.getBoundingClientRect(), points);
}

const same = (a, b) => a === b || (Boolean(a) && Boolean(b) && ["left", "top", "width", "height"].every((key) => a[key] === b[key]));

/** screenRect of pointsOf(shell), read every 200 ms while mounted. pointsOf: world points from the shell, or null. */
export function useScreenRect(shell, pointsOf) {
	const [rect, setRect] = useState(null);
	const latest = useRef(shell);
	useEffect(() => { latest.current = shell; });
	useEffect(() => {
		const read = () => { const next = screenRect(latest.current, pointsOf(latest.current)); setRect((previous) => (same(previous, next) ? previous : next)); };
		read();
		const timer = setInterval(read, 200);
		return () => clearInterval(timer);
	}, [pointsOf]);
	return rect;
}
