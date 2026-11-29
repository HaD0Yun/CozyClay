// The rail step's demonstration over the top view (studio-tour.jsx): while Draw rail is armed, a dotted line in front
// of the person and a pointer that presses, drags along it and lets go, again and again, so a visitor who has never
// drawn a rail sees the gesture before trying it. It is only a picture: it never takes the pointer, and it fades while
// the visitor's own stroke is down. The person's place comes from the board (data-cast-at, plan-cast-ring.jsx).
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ko } from "./locale.js";
import "./tour-rail-ghost.css";

/** Whether the visitor's pointer is down in the top view (their own stroke is being drawn). */
function useDrawing() {
	const [down, setDown] = useState(false);
	useEffect(() => {
		const press = (event) => { if (event.target instanceof Element && event.target.closest(".vp-inset")) setDown(true); };
		const lift = () => setDown(false);
		window.addEventListener("pointerdown", press, true);
		window.addEventListener("pointerup", lift, true);
		window.addEventListener("pointercancel", lift, true);
		return () => {
			window.removeEventListener("pointerdown", press, true);
			window.removeEventListener("pointerup", lift, true);
			window.removeEventListener("pointercancel", lift, true);
		};
	}, []);
	return down;
}

/** The person's place on the board in its pixels, followed while the step is up, or null before the board has drawn. */
function useCastSpot() {
	const [spot, setSpot] = useState(null);
	useEffect(() => {
		const read = () => {
			const [x, y] = (document.querySelector(".vp-inset")?.dataset.castAt ?? "").split(",").map(Number);
			setSpot((previous) => (Number.isFinite(x) && Number.isFinite(y) ? (previous?.x === x && previous?.y === y ? previous : { x, y }) : null));
		};
		read();
		const timer = setInterval(read, 250);
		return () => clearInterval(timer);
	}, []);
	return spot;
}

/** The demonstrated stroke in the board's pixels: a shallow arc in front of the person (toward the bottom of the plan,
 *  where a camera facing them stands), kept inside the board; the middle of the board's lower part without a person. */
function strokeFor(spot, width, height) {
	const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
	const cx = clamp(spot?.x ?? width / 2, width * 0.3, width * 0.7);
	const y = clamp((spot?.y ?? height * 0.5) + height * 0.24, height * 0.3, height * 0.86);
	const half = width * 0.26;
	return { from: [cx - half, y], bend: [cx, y - height * 0.08], to: [cx + half, y] };
}

export default function RailGhost({ box }) {
	const drawing = useDrawing(), spot = useCastSpot();
	const { from, bend, to } = strokeFor(spot, box.width, box.height);
	const path = `M ${from[0]} ${from[1]} Q ${bend[0]} ${bend[1]} ${to[0]} ${to[1]}`;
	return createPortal(
		<div className="tour-rail-ghost" data-drawing={drawing ? 1 : 0} style={{ left: box.left, top: box.top, width: box.width, height: box.height }} aria-hidden="true">
			<svg viewBox={`0 0 ${box.width} ${box.height}`}>
				<path className="tour-rail-ghost-track" d={path} pathLength="1" />
				<path className="tour-rail-ghost-ink" d={path} pathLength="1" />
			</svg>
			<span className="tour-rail-ghost-end" style={{ left: from[0], top: from[1] }}>{ko("press", "누르고", "按下")}</span>
			<span className="tour-rail-ghost-end" style={{ left: to[0], top: to[1] }}>{ko("let go", "놓기", "松开")}</span>
			<i className="tour-rail-ghost-hand" style={{ offsetPath: `path("${path}")` }} />
		</div>,
		document.body,
	);
}
