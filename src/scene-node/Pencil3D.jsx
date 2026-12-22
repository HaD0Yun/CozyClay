import { useEffect, useMemo, useRef, useState } from "react";
import { useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { useViewportTools } from "../viewport-tools.js";
import { addPencilStroke, pencilState, usePencilState } from "./pencil-store.js";

const STEP_PX = 4;
const SURFACE_LIFT = 0.014;
const GROUND = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);

export default function Pencil3D({ camRef }) {
	const { gl, scene, invalidate } = useThree();
	const { annotate } = useViewportTools();
	const { strokes } = usePencilState();
	const groupRef = useRef(null);
	const [live, setLive] = useState(null);
	const tools = useMemo(() => ({
		raycaster: new THREE.Raycaster(),
		ndc: new THREE.Vector2(),
		hit: new THREE.Vector3(),
		normal: new THREE.Vector3(),
		normalMat: new THREE.Matrix3(),
		fallbackPlane: new THREE.Plane(),
		dir: new THREE.Vector3(),
	}), []);

	useEffect(() => {
		const canvas = gl.domElement;
		document.documentElement.toggleAttribute("data-pencil-armed", annotate);
		if (!annotate) return undefined;

		const isOurs = (node) => {
			for (let cur = node; cur; cur = cur.parent) {
				if (cur === groupRef.current || cur.userData?.pencilIgnore) return true;
			}
			return false;
		};
		const pickWorldPoint = (clientX, clientY) => {
			const camera = camRef?.current;
			if (!camera) return null;
			const rect = canvas.getBoundingClientRect();
			if (rect.width <= 0 || rect.height <= 0) return null;
			tools.ndc.set(((clientX - rect.left) / rect.width) * 2 - 1, -(((clientY - rect.top) / rect.height) * 2 - 1));
			tools.raycaster.layers.set(0);
			tools.raycaster.setFromCamera(tools.ndc, camera);
			const hits = tools.raycaster.intersectObjects(scene.children, true);
			const meshHit = hits.find((h) => h.object.isMesh && h.object.visible && !isOurs(h.object) && h.object.name !== "grid-floor");
			if (meshHit) {
				const p = meshHit.point.clone();
				if (meshHit.face) {
					tools.normalMat.getNormalMatrix(meshHit.object.matrixWorld);
					tools.normal.copy(meshHit.face.normal).applyMatrix3(tools.normalMat).normalize();
					p.addScaledVector(tools.normal, SURFACE_LIFT);
				} else p.y += SURFACE_LIFT;
				return [p.x, p.y, p.z];
			}
			if (tools.raycaster.ray.intersectPlane(GROUND, tools.hit) && tools.hit.lengthSq() < 250000) {
				return [tools.hit.x, tools.hit.y + SURFACE_LIFT, tools.hit.z];
			}
			camera.getWorldDirection(tools.dir);
			const anchor = camera.position.clone().addScaledVector(tools.dir, 5);
			tools.fallbackPlane.setFromNormalAndCoplanarPoint(tools.dir.clone().negate(), anchor);
			if (tools.raycaster.ray.intersectPlane(tools.fallbackPlane, tools.hit)) {
				return [tools.hit.x, tools.hit.y, tools.hit.z];
			}
			return null;
		};

		let drawing = null;
		const onMove = (event) => {
			if (!drawing) return;
			event.preventDefault();
			if (Math.hypot(event.clientX - drawing.lastX, event.clientY - drawing.lastY) < STEP_PX) return;
			const pt = pickWorldPoint(event.clientX, event.clientY);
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
			const pt = pickWorldPoint(event.clientX, event.clientY);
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
	}, [annotate, gl, scene, camRef, tools, invalidate]);

	useEffect(() => { invalidate(); }, [strokes, invalidate]);

	return (
		<group ref={groupRef} userData={{ pencilIgnore: true, pick: false }}>
			{strokes.map((s) => (
				<Line key={s.id} points={s.points} color={s.color} lineWidth={3} depthTest depthWrite={false} />
			))}
			{live && live.points.length >= 2 && (
				<Line points={live.points} color={live.color} lineWidth={3} depthTest depthWrite={false} />
			)}
		</group>
	);
}
