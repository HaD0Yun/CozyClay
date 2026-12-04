import { memo, useEffect, useMemo } from "react";
import * as THREE from "three";
import { defaultCharacterTint } from "./app-stage.jsx";
import {
	PROXY_BODY_HEIGHT as BODY_HEIGHT, PROXY_BODY_RADIUS as BODY_RADIUS, PROXY_HEAD_LIFT,
	PROXY_HEAD_RADIUS as HEAD_RADIUS, PROXY_SIT_LEG_REACH, PROXY_SIT_TORSO_HEIGHT,
} from "./proxy-figure-shape.js";

function addPart(group, geometry, material, position) {
	const mesh = new THREE.Mesh(geometry, material);
	mesh.position.set(...position);
	mesh.castShadow = true;
	mesh.receiveShadow = true;
	mesh.frustumCulled = false;
	group.add(mesh);
	return mesh;
}

export function proxyYaw(rot, posture = "stand") {
	return (rot * Math.PI) / 180 + (posture === "lie" ? Math.PI : 0);
}

export const ProxyFigure = memo(function ProxyFigure({
	position,
	rot,
	tint,
	scale = 1,
	posture = "stand",
	pickId,
	selected,
}) {
	const seated = posture === "sit";
	const bodyHeight = seated ? PROXY_SIT_TORSO_HEIGHT : BODY_HEIGHT;
	const model = useMemo(() => {
		const bodyMaterial = new THREE.MeshStandardMaterial({
			color: tint ?? defaultCharacterTint({ model: "proxy-figure" }, 0),
			roughness: 0.66,
			metalness: 0,
			envMapIntensity: 0.35,
		});
		const group = new THREE.Group();
		// A box person (box previs, src/scene-form.js): boxes over the same extents the capsule had (character-kind.js
		// proxyFigureBounds reads these sizes), the head's top included. Sit adds the legs as a box along +z, the way it faces.
		const top = bodyHeight + PROXY_HEAD_LIFT + HEAD_RADIUS, width = BODY_RADIUS * 2;
		addPart(group, new THREE.BoxGeometry(width, top, width), bodyMaterial, [0, top / 2, 0]);
		if (seated) addPart(group, new THREE.BoxGeometry(width, width, PROXY_SIT_LEG_REACH - BODY_RADIUS), bodyMaterial,
			[0, BODY_RADIUS, (PROXY_SIT_LEG_REACH + BODY_RADIUS) / 2]);
		return group;
	}, [bodyHeight, seated, tint]);
	useEffect(() => () => {
		const materials = new Set();
		model.traverse(node => {
			if (!node.isMesh) return;
			node.geometry.dispose();
			materials.add(node.material);
		});
		for (const material of materials) material.dispose();
	}, [model]);

	return (
		<group
			position={position}
			rotation={[0, proxyYaw(rot, posture), 0]}
			scale={scale}
			userData={pickId ? { characterPick: pickId, selected: !!selected } : undefined}
		>
			<group position={posture === "lie" ? [0, BODY_RADIUS, 0] : [0, 0, 0]} rotation={posture === "lie" ? [-Math.PI / 2, 0, 0] : [0, 0, 0]}>
				<primitive object={model} />
			</group>
		</group>
	);
});

