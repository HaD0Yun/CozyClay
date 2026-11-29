// Where things in the scene are on the page, for the tour's marks over the viewport (tour-object-cue.jsx,
// tour-rail-dots.jsx): world points projected with the scene view's camera into the viewport pane, followed while a
// step is up (the visitor keeps moving the view).
import { useEffect, useRef, useState } from "react";
import * as THREE from "three";

const at = new THREE.Vector3();

/** World points ({ x, y, z }) on the page: the rectangle around them in page pixels, or null when any is behind the
 *  camera, all are off the viewport, or the viewport looks through a shot camera. */
function screenRect(shell, points) {
	const camera = shell?.editorCamRef?.current, pane = shell?.mainPaneRef?.current;
	if (!camera || !pane || shell?.lookThroughShot || !points?.length) return null;
	const box = pane.getBoundingClientRect();
	let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
	for (const point of points) {
		at.set(point.x, point.y, point.z).project(camera);
		if (at.z >= 1) return null;
		const x = box.left + ((at.x + 1) / 2) * box.width, y = box.top + ((1 - at.y) / 2) * box.height;
		left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = Math.max(bottom, y);
	}
	if (right < box.left || left > box.right || bottom < box.top || top > box.bottom) return null;
	return { left: Math.round(left), top: Math.round(top), width: Math.round(right - left), height: Math.round(bottom - top) };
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
