import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Color, GreaterDepth, Object3D } from "three";
import { useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import { GIZMO_LAYER } from "../dualview.jsx";
import { useViewportTools } from "../viewport-tools.js";
import { pencilColor } from "./pencil-store.js";
import { beginStroke, overdrawn, pictureOf, pointsOf, remember, spliced, turnedOver } from "./stroke/live-stroke.js";
import { follower, standing } from "./stroke/stroke-anchor.js";

const TURN_PX = 40; // of a wheel or two fingers for one place deeper

/** Draws strokes that go past, behind and round the things in the picture. While one is drawn a wheel or two fingers move its
 * last part deeper or nearer, and Shift lets it miss what it passes. A click on one turns that part over, and one that
 * starts and ends on another takes the place of what lies between. */
export default function Pencil3D({ camRef, paneRef, shotAspect = null, strokes, run }) {
	const { gl, scene, invalidate } = useThree();
	const { annotate } = useViewportTools();
	const [live, setLive] = useState(null);
	const kept = useRef(strokes);

	useEffect(() => {
		const canvas = gl.domElement;
		document.documentElement.toggleAttribute("data-pencil-armed", annotate);
		if (!annotate) return undefined;

		let drawing = null;
		const show = (points) => { setLive(points); invalidate(); };
		const render = () => {
			drawing.frame = 0;
			const line = drawing.stroke.live();
			if (line) show({ color: drawing.color, points: pointsOf(line) });
		};
		const soon = () => { drawing.frame ||= requestAnimationFrame(render); };
		const at = (event) => ({ x: event.clientX, y: event.clientY });
		const stop = () => {
			cancelAnimationFrame(drawing?.frame);
			drawing = null;
			for (const [type, listener] of during) window.removeEventListener(type, listener, true);
			show(null);
		};
		const onMove = (event) => {
			event.preventDefault();
			drawing.moved ||= Math.hypot(event.clientX - drawing.start.x, event.clientY - drawing.start.y) > 4;
			if (drawing.moved && drawing.stroke.move(at(event), event.shiftKey)) soon();
		};
		const onWheel = (event) => {
			event.preventDefault();
			event.stopImmediatePropagation();
			drawing.wheel += event.deltaY;
			const by = Math.trunc(drawing.wheel / TURN_PX);
			drawing.wheel -= by * TURN_PX;
			if (by && drawing.stroke.turn(Math.sign(by))) soon();
		};
		const onUp = (event) => {
			event.preventDefault();
			event.stopPropagation();
			const { stroke, color, picture, moved, start } = drawing, end = at(event), strokes = standing(scene, kept.current);
			stop();
			if (!moved) {
				const turned = turnedOver(strokes, picture, start);
				if (turned) remember(run("pencil.replace", { id: turned.id, points: pointsOf(turned.line) }).affectedIds?.[0], turned.line);
				return;
			}
			const over = overdrawn(strokes, picture, stroke.pixels, end), line = stroke.done(end, over);
			if (!line) return;
			if (over) run("pencil.replace", { id: over.stroke.id, points: spliced(over, line), on: over.stroke.on });
			else remember(run("pencil.add", { color, points: pointsOf(line), on: line.on }).affectedIds?.[0], line);
		};
		const during = [["pointermove", onMove], ["pointerup", onUp], ["pointercancel", stop], ["wheel", onWheel]];
		const onDown = (event) => {
			if (event.button !== 0 || event.altKey || event.target !== canvas || !camRef?.current) return;
			const picture = pictureOf(camRef.current, canvas, paneRef?.current, shotAspect), start = at(event);
			if (!picture) return;
			event.preventDefault();
			event.stopPropagation();
			drawing = { stroke: beginStroke(scene, picture, start), picture, start, color: pencilColor(), wheel: 0, frame: 0, moved: false };
			for (const [type, listener] of during) window.addEventListener(type, listener, { capture: true, passive: false });
		};
		canvas.addEventListener("pointerdown", onDown, true);
		return () => {
			document.documentElement.removeAttribute("data-pencil-armed");
			canvas.removeEventListener("pointerdown", onDown, true);
			stop();
		};
	}, [annotate, gl, scene, camRef, paneRef, shotAspect, invalidate, run]);

	useEffect(() => { kept.current = strokes; invalidate(); }, [strokes, invalidate]);

	const lines = live?.points.length >= 2 ? [...strokes, { id: "live", ...live }] : strokes;
	return (
		<group userData={{ pencilIgnore: true, pick: false, noInk: true }}>
			{lines.map(({ on, ...line }) => <Carried key={line.id} on={on}><Rope {...line} through={annotate} /></Carried>)}
		</group>
	);
}

/** Stands where the part `on` leads to has gone. The matrix is set as the scene's are, so that a recording has it too. */
function Carried({ on, children }) {
	const scene = useThree((state) => state.scene), group = useRef(null);
	useLayoutEffect(() => {
		const follow = on && follower(on), at = group.current;
		at.matrixAutoUpdate = false;
		at.updateMatrixWorld = function () {
			if (!follow?.to(scene, this.matrix)) this.matrix.identity();
			this.visible = !follow?.hidden();
			Object3D.prototype.updateMatrixWorld.call(this, true);
		};
	}, [on, scene]);
	return <group ref={group}>{children}</group>;
}

const WIDTH = 6;

/** A plump line: a dark edge that lifts it off the picture, its colour, and a light along its back. With the pencil in hand,
 * what lies behind a thing shows faintly `through` it. */
const Rope = memo(function Rope({ points, color, through }) {
	const [edge, light, dim] = useMemo(() => [new Color(color).multiplyScalar(0.28), new Color(color).lerp(new Color("#fff"), 0.55), new Color(color).lerp(new Color("#555"), 0.6)], [color]);
	const same = { points, depthWrite: false };
	return <>
		<Line {...same} color={edge} lineWidth={WIDTH + 2.5} renderOrder={20} />
		<Line {...same} color={color} lineWidth={WIDTH} renderOrder={21} />
		<Line {...same} color={light} lineWidth={WIDTH * 0.28} renderOrder={22} />
		{through && <Line {...same} color={dim} lineWidth={WIDTH * 0.6} depthFunc={GreaterDepth} layers={GIZMO_LAYER} renderOrder={19} />}
	</>;
});
