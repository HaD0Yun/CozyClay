import { useEffect, useMemo, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { GIZMO_LAYER } from "../dualview.jsx";
import { bodyShown } from "../object-gizmo-parts.js";
import { shotCameraBody } from "./shot-camera-body.js";
import { BORDER, centreMark, cornerMarks, pictureMatrix, sightLines, upMark } from "./shot-camera-view.js";

// How far out the picture is drawn, in metres.
const REACH = 1.6;
const IDLE = "#dadada", SELECTED = "#efbd63", EDGE = "#111";
const noPick = () => null;
const flat = { transparent: true, depthWrite: false, toneMapped: false };

/**
 * The shot camera in the editor view: a camera body, and the picture it takes as a frame at the end of its sight, with
 * the corners and the centre marked and a small triangle on the side that is up. Lens, roll and shift are read every
 * frame, so the frame is the shot also while it plays. On GIZMO_LAYER: no export, capture or shot card draws it.
 */
export function ShotCameraGhost({ camRef, aspect, optics, visible, selected }) {
	const groupRef = useRef(null), viewRef = useRef(null), bodyRef = useRef(null), fadeRef = useRef(null);
	const invalidate = useThree(state => state.invalidate);
	const body = useMemo(() => shotCameraBody(), []);
	const marks = useMemo(() => ({ corners: cornerMarks(aspect), centre: centreMark(aspect), up: upMark(aspect) }), [aspect]);
	const sight = useMemo(() => sightLines(selected ? SELECTED : IDLE, selected), [selected]);
	useEffect(() => () => body.dispose(), [body]);
	useEffect(() => {
		groupRef.current?.traverse(node => node.layers.set(GIZMO_LAYER));
		invalidate();
	}, [visible, selected, invalidate]);
	useFrame(({ camera }) => {
		const cam = camRef.current, group = groupRef.current;
		if (!cam || !group) return;
		group.position.copy(cam.position);
		group.quaternion.copy(cam.quaternion);
		pictureMatrix(viewRef.current.matrix, cam.fov, aspect, optics, REACH);
		viewRef.current.matrixWorldNeedsUpdate = true;
		// From its own place the body and the sight lines are in the way of the shot; the frame stays, as the edge of the picture.
		group.updateMatrixWorld();
		const shown = bodyShown(camera.position, bodyRef.current);
		bodyRef.current.visible = fadeRef.current.visible = shown > 0;
		for (const mesh of [...bodyRef.current.children, ...fadeRef.current.children]) mesh.material.opacity = (mesh.userData.opacity ?? 1) * shown;
	});
	if (!visible) return null;
	const color = selected ? SELECTED : IDLE;
	return (
		<group ref={groupRef}>
			<group ref={bodyRef}>
				<mesh userData={{ shotCameraPick: true }} geometry={body}>
					<meshBasicMaterial color={selected ? SELECTED : "#fff"} vertexColors transparent toneMapped={false} fog={false} side={THREE.DoubleSide} />
				</mesh>
			</group>
			<group ref={viewRef} matrixAutoUpdate={false}>
				<group ref={fadeRef}>
					{selected && <mesh raycast={noPick} position={[0, 0, -1]} userData={{ opacity: 0.05 }}>
						<planeGeometry args={[2, 2]} />
						<meshBasicMaterial {...flat} color={color} side={THREE.DoubleSide} />
					</mesh>}
					<Line {...flat} userData={{ opacity: 0.8 }} points={sight.points} vertexColors={sight.colors} segments lineWidth={1.1} raycast={noPick} />
					<Line {...flat} userData={{ opacity: 0.6 }} points={marks.centre} segments color={color} lineWidth={1.1} raycast={noPick} />
				</group>
				<mesh raycast={noPick}>
					<bufferGeometry key={aspect}><bufferAttribute attach="attributes-position" args={[marks.up, 3]} /></bufferGeometry>
					<meshBasicMaterial {...flat} color={color} side={THREE.DoubleSide} />
				</mesh>
				{/* A fine dark edge keeps the frame legible over a bright set. */}
				<Line {...flat} points={BORDER} color={EDGE} opacity={0.4} lineWidth={2.6} raycast={noPick} />
				<Line {...flat} points={BORDER} color={color} opacity={0.75} lineWidth={1.1} renderOrder={1} raycast={noPick} />
				<Line {...flat} points={marks.corners} segments color={color} lineWidth={2.8} renderOrder={1} raycast={noPick} />
			</group>
		</group>
	);
}
