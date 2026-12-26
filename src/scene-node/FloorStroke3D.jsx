import { useEffect, useRef, useState } from "react";
import { useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import { floorPointIn, pointerNdc } from "./surface-pick.js";

const STEP_M = 0.06;

/** Draws a rail or a travel path straight on the floor of the 3D view, or `height` above it, under the pointer; the Top-View (planview.jsx) takes the same stroke. */
export default function FloorStroke3D({ armed, camRef, paneRef, shotAspect = null, height = 0, onStroke }) {
	const { gl, invalidate } = useThree();
	const [live, setLive] = useState(null);
	const commit = useRef(onStroke);
	useEffect(() => { commit.current = onStroke; });
	useEffect(() => {
		if (!armed) return undefined;
		const canvas = gl.domElement;
		const floorAt = (event) => {
			const camera = camRef.current, at = camera && pointerNdc(event, camera, canvas, paneRef.current, shotAspect);
			return at ? floorPointIn(camera, at, height) : null;
		};
		let stroke = null;
		const show = (points) => { setLive(points); invalidate(); };
		const onMove = (event) => {
			const p = floorAt(event), tail = stroke.at(-1);
			if (!p || Math.hypot(p.x - tail.x, p.z - tail.z) <= STEP_M) return;
			stroke.push(p);
			show([...stroke]);
		};
		const stop = () => {
			stroke = null;
			window.removeEventListener("pointermove", onMove, true);
			window.removeEventListener("pointerup", onUp, true);
			window.removeEventListener("pointercancel", stop, true);
			show(null);
		};
		const onUp = (event) => {
			event.stopPropagation();
			const done = stroke;
			stop();
			if (done.length >= 2) commit.current(done);
		};
		const onDown = (event) => {
			if (event.button !== 0 || event.altKey || event.target !== canvas) return;
			const p = floorAt(event);
			if (!p) return;
			event.preventDefault();
			event.stopPropagation();
			stroke = [p];
			window.addEventListener("pointermove", onMove, true);
			window.addEventListener("pointerup", onUp, true);
			window.addEventListener("pointercancel", stop, true);
		};
		canvas.addEventListener("pointerdown", onDown, true);
		return () => {
			canvas.removeEventListener("pointerdown", onDown, true);
			stop();
		};
	}, [armed, gl, camRef, paneRef, shotAspect, height, invalidate]);
	return live?.length >= 2 ? (
		<group userData={{ pencilIgnore: true, pick: false, noInk: true }}>
			<Line points={live.map(({ x, z }) => [x, height + 0.03, z])} color="#ffbf47" lineWidth={3} depthTest={false} />
		</group>
	) : null;
}
