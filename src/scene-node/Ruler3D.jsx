import { useEffect, useRef, useState } from "react";
import { useThree } from "@react-three/fiber";
import { Billboard, Line } from "@react-three/drei";
import { GIZMO_LAYER } from "../dualview.jsx";
import { useViewportTools } from "../viewport-tools.js";
import { pointerNdc, surfacePointIn } from "./surface-pick.js";
import { Text } from "./viewport-label.jsx";

const COLOR = "#ffbf47";
const NOTHING = { points: [], reach: 0 };
const editorOnly = (group) => group?.traverse((node) => node.layers.set(GIZMO_LAYER));

/** Show > Ruler: two clicks on surfaces measure the straight distance between them; a third starts again. */
export default function Ruler3D({ camRef, paneRef, shotAspect = null }) {
	const { gl, scene, invalidate } = useThree();
	const { measure } = useViewportTools();
	const [{ points, reach }, setPicked] = useState(NOTHING);
	const groupRef = useRef(null);
	useEffect(() => {
		if (!measure) return undefined;
		const canvas = gl.domElement;
		const onDown = (event) => {
			if (event.button !== 0 || event.altKey || event.target !== canvas) return;
			const camera = camRef.current, at = camera && pointerNdc(event, camera, canvas, paneRef.current, shotAspect);
			const point = at && surfacePointIn(scene, camera, at);
			if (!point) return;
			event.preventDefault();
			event.stopPropagation();
			// the marks and the number keep one size on screen, whatever the distance
			const reach = Math.hypot(...camera.position.toArray().map((value, axis) => value - point[axis]));
			setPicked((picked) => ({ points: picked.points.length === 1 ? [...picked.points, point] : [point], reach }));
		};
		canvas.addEventListener("pointerdown", onDown, true);
		return () => {
			canvas.removeEventListener("pointerdown", onDown, true);
			setPicked(NOTHING);
		};
	}, [measure, gl, scene, camRef, paneRef, shotAspect]);
	useEffect(() => { editorOnly(groupRef.current); invalidate(); }, [points, invalidate]);
	if (!measure || !points.length) return null;
	const [from, to = from] = points, size = reach * 0.035;
	const middle = from.map((value, axis) => (value + to[axis]) / 2);
	const metres = Math.hypot(...from.map((value, axis) => to[axis] - value));
	return (
		<group ref={groupRef} userData={{ pencilIgnore: true, pick: false }}>
			{points.map((point, index) => (
				<mesh key={index} position={point} renderOrder={999}>
					<sphereGeometry args={[size * 0.2, 12, 8]} />
					<meshBasicMaterial color={COLOR} depthTest={false} toneMapped={false} />
				</mesh>
			))}
			{points.length === 2 && <>
				<Line points={points} color={COLOR} lineWidth={2} depthTest={false} renderOrder={999} />
				<Billboard position={middle}>
					<Text position={[0, size, 0]} fontSize={size} color="#ffffff" outlineWidth={size * 0.12} outlineColor="#1e1e1e" renderOrder={1000} material-depthTest={false}>
						{metres.toFixed(2) + " m"}
					</Text>
				</Billboard>
			</>}
		</group>
	);
}
