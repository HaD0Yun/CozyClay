// The tour's pick step (studio-tour-steps.jsx): the cube the tour put on the stage is outlined on the viewport and a
// dashed line runs to it from the step's card, so a first-time visitor sees which thing "the cube" is and where to
// click. It is only a picture: it never takes the pointer, and it follows the cube while the view moves.
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import * as THREE from "three";
import { ko } from "./locale.js";
import { useScreenRect } from "./tour-screen.js";

const PAD = 10;
const corner = new THREE.Vector3();

/** The corners of the first cube on the stage, in the world, as the Studio places a primitive (base pivot, scaled,
 *  turned on its own axes); null without a cube. */
function cubeCorners(shell) {
	const cube = (shell?.sceneObjects ?? []).find((object) => object?.renderer === "cube" && object.footprint && !object.hidden);
	if (!cube) return null;
	const w = (cube.footprint.width * (cube.scaleX ?? 1)) / 2, d = (cube.footprint.depth * (cube.scaleZ ?? 1)) / 2, h = (cube.height ?? 1) * (cube.scaleY ?? 1);
	const turn = new THREE.Euler(((cube.rotX ?? 0) * Math.PI) / 180, ((cube.rot ?? 0) * Math.PI) / 180, ((cube.rotZ ?? 0) * Math.PI) / 180, "XYZ");
	return [-w, w].flatMap((x) => [0, h].flatMap((y) => [-d, d].map((z) => {
		corner.set(x, y, z).applyEuler(turn);
		return { x: corner.x + (Number(cube.x) || 0), y: corner.y + (Number(cube.y) || 0), z: corner.z + (Number(cube.z) || 0) };
	})));
}

/** The tour card's rectangle on the page, followed (it settles after the step's text renders). */
function useCardRect() {
	const [rect, setRect] = useState(null);
	useEffect(() => {
		const read = () => {
			const box = document.querySelector(".tour-card")?.getBoundingClientRect();
			const next = box ? { left: Math.round(box.left), top: Math.round(box.top), right: Math.round(box.right), bottom: Math.round(box.bottom) } : null;
			setRect((previous) => (previous && next && ["left", "top", "right", "bottom"].every((key) => previous[key] === next[key]) ? previous : next));
		};
		read();
		const timer = setInterval(read, 250);
		return () => clearInterval(timer);
	}, []);
	return rect;
}

const clamp = (value, low, high) => Math.min(Math.max(value, low), high);

export default function ObjectCue({ shell }) {
	const rect = useScreenRect(shell, cubeCorners), card = useCardRect();
	if (!rect) return null;
	const box = { left: rect.left - PAD, top: rect.top - PAD, right: rect.left + rect.width + PAD, bottom: rect.top + rect.height + PAD };
	// the line: from the card's edge nearest the cube to the outline's edge nearest the card
	const mid = { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2 };
	const from = card ? { x: clamp(mid.x, card.left, card.right), y: clamp(mid.y, card.top, card.bottom) } : null;
	const to = from ? { x: clamp(from.x, box.left, box.right), y: clamp(from.y, box.top, box.bottom) } : null;
	const apart = from && to && Math.hypot(to.x - from.x, to.y - from.y) > 24;
	return createPortal(
		<div className="tour-object-cue" aria-hidden="true">
			{apart && (
				<svg className="tour-object-cue-line">
					<line x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
					<circle cx={to.x} cy={to.y} r="4" />
				</svg>
			)}
			<i className="tour-object-cue-box" style={{ left: box.left, top: box.top, width: box.right - box.left, height: box.bottom - box.top }} />
			<span className="tour-object-cue-label" style={{ left: mid.x, top: box.top }}>{ko("click the cube", "큐브를 클릭", "点击立方体")}</span>
		</div>,
		document.body,
	);
}
