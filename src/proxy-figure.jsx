import { memo, useEffect, useMemo } from "react";
import * as THREE from "three";
import { defaultCharacterTint } from "./app-stage.jsx";
import { buildProxyFigure, proxyYaw } from "./proxy-figure-parts.js";

export const ProxyFigure = memo(function ProxyFigure({
	position,
	rot,
	tint,
	scale = 1,
	posture = "stand",
	pickId,
	selected,
}) {
	const figure = useMemo(() => buildProxyFigure(new THREE.MeshStandardMaterial({
		color: tint ?? defaultCharacterTint({ model: "proxy-figure" }, 0),
		roughness: 0.66,
		metalness: 0,
		envMapIntensity: 0.35,
	})), [tint]);
	const lift = Math.max(0, (position?.[1] ?? 0) / (scale || 1));
	figure.pose(posture, lift);
	// the export poses the figure per frame through this (App.jsx, proxy-figure-parts.js placeProxyFigure); its y is the
	// figure's height in world metres
	const poseProxy = useMemo(() => (nextPosture, y = 0) => figure.pose(nextPosture, Math.max(0, y / (scale || 1))), [figure, scale]);
	useEffect(() => () => {
		const materials = new Set();
		figure.root.traverse(node => {
			if (!node.isMesh) return;
			node.geometry.dispose();
			materials.add(node.material);
		});
		for (const material of materials) material.dispose();
	}, [figure]);

	return (
		<group
			position={position}
			rotation={[0, proxyYaw(rot), 0]}
			scale={scale}
			userData={pickId ? { characterPick: pickId, selected: !!selected, poseProxy } : { poseProxy }}
		>
			<primitive object={figure.root} />
		</group>
	);
});
