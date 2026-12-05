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
	// one solid colour, matte, with no reflection: the box person carries place, size and posture, not a surface
	const figure = useMemo(() => buildProxyFigure(new THREE.MeshStandardMaterial({
		color: tint ?? defaultCharacterTint({ model: "proxy-figure" }, 0),
		roughness: 1,
		metalness: 0,
		envMapIntensity: 0,
	})), [tint]);
	figure.pose(posture);
	// the export poses the figure per frame through this (App.jsx, proxy-figure-parts.js placeProxyFigure)
	const poseProxy = useMemo(() => nextPosture => figure.pose(nextPosture), [figure]);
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
