import { useEffect, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { GIZMO_LAYER } from "../dualview.jsx";
import { bodyShown } from "../object-gizmo-parts.js";

// How far out the picture is drawn, in metres.
const REACH = 1.6;
// Drawn in the picture's own measure: its edges are at 1, its plane at depth 1. The scale of a frame makes them real.
const CORNERS = [[-1, 1, -1], [1, 1, -1], [1, -1, -1], [-1, -1, -1]];
const EDGES = CORNERS.flatMap(corner => [[0, 0, 0], corner]);
const BORDER = [...CORNERS, CORNERS[0]];
const UP = new Float32Array([-0.18, 1.07, -1, 0.18, 1.07, -1, 0, 1.32, -1]);
const noPick = () => null;

/**
 * The shot camera in the editor view: a camera body, and the picture it takes as a tinted pane at the end of its sight
 * lines, with a triangle on the side that is up. Lens and roll are read off the camera itself every frame, so
 * the pane is the shot also while it plays. On GIZMO_LAYER: no export, capture or shot card draws it.
 */
export function ShotCameraGhost({ camRef, aspect, visible, selected }) {
	const groupRef = useRef(null), viewRef = useRef(null), bodyRef = useRef(null), paneRef = useRef(null), linesRef = useRef(null);
	const invalidate = useThree(state => state.invalidate);
	useEffect(() => {
		groupRef.current?.traverse(node => node.layers.set(GIZMO_LAYER));
		invalidate();
	}, [visible, selected, invalidate]);
	useFrame(({ camera }) => {
		const cam = camRef.current, group = groupRef.current;
		if (!cam || !group) return;
		group.position.copy(cam.position);
		group.quaternion.copy(cam.quaternion);
		const high = Math.tan(THREE.MathUtils.degToRad(cam.fov) / 2) * REACH;
		viewRef.current.scale.set(high * aspect, high, REACH);
		// From its own place the body hides the shot and the pane tints it; the border stays, as the edge of the picture.
		group.updateMatrixWorld();
		const shown = bodyShown(camera.position, bodyRef.current);
		bodyRef.current.visible = paneRef.current.visible = shown > 0;
		for (const mesh of [...bodyRef.current.children, ...paneRef.current.children, linesRef.current]) mesh.material.opacity = (mesh.userData.opacity ?? 1) * shown;
	});
	if (!visible) return null;
	const color = selected ? "#ffb454" : "#7db4ea", dark = selected ? "#d98f2b" : "#33679c";
	return (
		<group ref={groupRef}>
			<group ref={bodyRef}>
				<mesh userData={{ shotCameraPick: true }} position={[0, 0, 0.1]}>
					<boxGeometry args={[0.16, 0.18, 0.28]} />
					<meshBasicMaterial color={dark} transparent />
				</mesh>
				{[-0.02, 0.17].map(z => (
					<mesh key={z} userData={{ shotCameraPick: true }} rotation={[0, 0, Math.PI / 2]} position={[0, 0.17, z]}>
						<cylinderGeometry args={[0.09, 0.09, 0.06, 24]} />
						<meshBasicMaterial color={color} transparent />
					</mesh>
				))}
				<mesh userData={{ shotCameraPick: true }} rotation={[-Math.PI / 2, 0, 0]} position={[0, 0, -0.1]}>
					<cylinderGeometry args={[0.05, 0.085, 0.13, 24, 1, true]} />
					<meshBasicMaterial color={color} transparent side={THREE.DoubleSide} />
				</mesh>
			</group>
			<group ref={viewRef}>
				<group ref={paneRef}>
					<mesh raycast={noPick} position={[0, 0, -1]} userData={{ opacity: selected ? 0.16 : 0.1 }}>
						<planeGeometry args={[2, 2]} />
						<meshBasicMaterial color={color} transparent side={THREE.DoubleSide} depthWrite={false} />
					</mesh>
					<mesh raycast={noPick}>
						<bufferGeometry><bufferAttribute attach="attributes-position" array={UP} count={3} itemSize={3} /></bufferGeometry>
						<meshBasicMaterial color={color} transparent side={THREE.DoubleSide} />
					</mesh>
				</group>
				<Line ref={linesRef} userData={{ opacity: 0.55 }} points={EDGES} segments color={color} lineWidth={1.2} transparent depthWrite={false} raycast={noPick} />
				<Line points={BORDER} color={color} lineWidth={2.2} depthWrite={false} raycast={noPick} />
			</group>
		</group>
	);
}
