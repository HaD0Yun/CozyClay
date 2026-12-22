import { useEffect, useState } from "react";
import { useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import { pointerNdc, surfacePointIn } from "./surface-pick.js";
import { useViewportTools } from "../viewport-tools.js";
import { addPencilStroke, pencilState, usePencilState } from "./pencil-store.js";

const STEP_PX = 4;

export default function Pencil3D({ camRef, paneRef, shotAspect = null }) {
	const { gl, scene, invalidate } = useThree();
	const { annotate } = useViewportTools();
	const { strokes } = usePencilState();
	const [live, setLive] = useState(null);

	useEffect(() => {
		const canvas = gl.domElement;
		document.documentElement.toggleAttribute("data-pencil-armed", annotate);
		if (!annotate) return undefined;

		const pickWorldPoint = (event) => {
			const camera = camRef?.current, at = camera && pointerNdc(event, camera, canvas, paneRef?.current, shotAspect);
			return at ? surfacePointIn(scene, camera, at) : null;
		};

		let drawing = null;
		const onMove = (event) => {
			if (!drawing) return;
			event.preventDefault();
			if (Math.hypot(event.clientX - drawing.lastX, event.clientY - drawing.lastY) < STEP_PX) return;
			const pt = pickWorldPoint(event);
			if (!pt) return;
			drawing.lastX = event.clientX;
			drawing.lastY = event.clientY;
			drawing.points.push(pt);
			setLive({ color: drawing.color, points: drawing.points.slice() });
			invalidate();
		};
		const finish = () => {
			const done = drawing;
			drawing = null;
			window.removeEventListener("pointermove", onMove, true);
			window.removeEventListener("pointerup", onUp, true);
			window.removeEventListener("pointercancel", onCancel, true);
			setLive(null);
			invalidate();
			if (done && done.points.length >= 2) {
				addPencilStroke({ id: `pencil-${crypto.randomUUID()}`, color: done.color, points: done.points });
			}
		};
		const onUp = (event) => {
			if (!drawing) return;
			event.preventDefault();
			event.stopPropagation();
			finish();
		};
		const onCancel = () => {
			drawing = null;
			window.removeEventListener("pointermove", onMove, true);
			window.removeEventListener("pointerup", onUp, true);
			window.removeEventListener("pointercancel", onCancel, true);
			setLive(null);
			invalidate();
		};
		const onDown = (event) => {
			if (event.button !== 0 || event.altKey || event.target !== canvas) return;
			const pt = pickWorldPoint(event);
			if (!pt) return;
			event.preventDefault();
			event.stopPropagation();
			drawing = { color: pencilState().color, points: [pt], lastX: event.clientX, lastY: event.clientY };
			window.addEventListener("pointermove", onMove, true);
			window.addEventListener("pointerup", onUp, true);
			window.addEventListener("pointercancel", onCancel, true);
		};
		canvas.addEventListener("pointerdown", onDown, true);
		return () => {
			document.documentElement.removeAttribute("data-pencil-armed");
			canvas.removeEventListener("pointerdown", onDown, true);
			onCancel();
		};
	}, [annotate, gl, scene, camRef, paneRef, shotAspect, invalidate]);

	useEffect(() => { invalidate(); }, [strokes, invalidate]);

	return (
		<group userData={{ pencilIgnore: true, pick: false, noInk: true }}>
			{strokes.map((s) => (
				<Line key={s.id} points={s.points} color={s.color} lineWidth={3} depthTest depthWrite={false} />
			))}
			{live && live.points.length >= 2 && (
				<Line points={live.points} color={live.color} lineWidth={3} depthTest depthWrite={false} />
			)}
		</group>
	);
}
