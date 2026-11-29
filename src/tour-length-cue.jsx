// The tour's length step (studio-tour-steps.jsx): the new shot is a short cut, and the visitor stretches it over the
// whole take. Where its right edge goes is shown on the timeline: a ring on the edge to drag, a dashed mark at the
// take's last frame, and an arrow between them. It is only a picture: it never takes the pointer, and it follows the
// timeline as it scrolls or resizes.
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ko } from "./locale.js";

const round = (value) => Math.round(value);

/** Where the first shot's end edge is and where it should go (the take's last frame), in page pixels, or null. */
function readSpots(shell) {
	const block = document.querySelector(".tl-shot-block"), lane = document.querySelector(".tl-lane.shots");
	const edge = block?.querySelector(".tl-shot-edge.end"), shot = shell?.shots?.[0], frames = Number(shell?.tlFrameCount) || 0;
	if (!block || !lane || !edge || !shot || !frames) return null;
	// the block's fractions of the timeline's span (its --tl-f-end) give the span's frames, so the take's end is placed on the same scale
	const endFraction = parseFloat(block.style.getPropertyValue("--tl-f-end"));
	if (!(endFraction > 0)) return null;
	const span = (shot.endFrame + 1) / endFraction, laneBox = lane.getBoundingClientRect(), edgeBox = edge.getBoundingClientRect();
	const target = laneBox.left + Math.min(1, frames / span) * laneBox.width;
	return {
		edge: { x: round(edgeBox.left + edgeBox.width / 2), y: round(edgeBox.top + edgeBox.height / 2) },
		target: { x: round(target), top: round(laneBox.top), bottom: round(laneBox.bottom) },
	};
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export default function LengthCue({ shell }) {
	const [spots, setSpots] = useState(null);
	useEffect(() => {
		const read = () => { const next = readSpots(shell); setSpots((previous) => (same(previous, next) ? previous : next)); };
		read();
		const timer = setInterval(read, 200);
		return () => clearInterval(timer);
	}, [shell]);
	if (!spots) return null;
	const { edge, target } = spots, apart = target.x - edge.x > 24;
	return createPortal(
		<div className="tour-length-cue" aria-hidden="true">
			{apart && (
				<svg className="tour-object-cue-line">
					<line x1={edge.x + 12} y1={edge.y} x2={target.x - 6} y2={edge.y} />
					<path d={`M ${target.x - 6} ${edge.y} l -8 -5 v 10 z`} />
				</svg>
			)}
			<i className="tour-length-cue-mark" style={{ left: target.x, top: target.top, height: target.bottom - target.top }} />
			<span className="tour-length-cue-label" style={{ left: target.x, top: target.top }}>{ko("drag the edge to here", "여기까지 끌기", "拖到这里")}</span>
			<div className="tour-dot-cue" style={{ left: edge.x, top: edge.y }}><i className="tour-dot-cue-ring" /></div>
		</div>,
		document.body,
	);
}
