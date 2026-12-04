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

// Seated higher than this over the floor (a chair, a sofa; box previs), the lower legs hang from the knees to the floor.
const HANG = 0.15;
// The seated parts, metres in the figure's own frame (the pin is the hips): torso and leg radius, how far the torso's
// axis sits behind the hips, and where the knees are ahead of them.
const SIT_TORSO_R = 0.17, SIT_LEG_R = 0.1, SIT_BACK = -0.08, SIT_KNEE = PROXY_SIT_LEG_REACH - 0.1;

/**
 * The capsule figure's parts for every posture at once: standing (lying is the same parts turned flat) and seated, with
 * a lower-leg cylinder of unit height. pose(posture, lift) shows the parts of that posture and stretches the lower legs
 * to `lift` (the figure's height over the floor in its own units), with no new geometry, so the export can pose it per
 * frame (App.jsx, the export's per-frame placement of capsule figures) as the stage does per render.
 */
function buildFigure(material) {
	const root = new THREE.Group(), turn = new THREE.Group(), standing = new THREE.Group(), seated = new THREE.Group();
	root.add(turn); turn.add(standing, seated);
	addPart(standing, new THREE.CapsuleGeometry(BODY_RADIUS, BODY_HEIGHT - BODY_RADIUS * 2, 12, 20), material, [0, BODY_HEIGHT / 2, 0]);
	addPart(standing, new THREE.SphereGeometry(HEAD_RADIUS, 16, 12), material, [0, BODY_HEIGHT + PROXY_HEAD_LIFT, 0]);
	// Seated (box previs): the pin is the hips; the torso leans its back toward the seat's back, slimmer than the
	// standing body so it fits a chair, the thighs run forward to the knees and the lower legs hang from them.
	addPart(seated, new THREE.CapsuleGeometry(SIT_TORSO_R, PROXY_SIT_TORSO_HEIGHT - SIT_TORSO_R * 2, 12, 20), material, [0, PROXY_SIT_TORSO_HEIGHT / 2, SIT_BACK]);
	addPart(seated, new THREE.SphereGeometry(HEAD_RADIUS, 16, 12), material, [0, PROXY_SIT_TORSO_HEIGHT + PROXY_HEAD_LIFT, SIT_BACK]);
	const thighs = addPart(seated, new THREE.CapsuleGeometry(SIT_LEG_R, SIT_KNEE - SIT_BACK, 12, 20), material, [0, SIT_LEG_R, (SIT_KNEE + SIT_BACK) / 2]);
	thighs.rotation.x = Math.PI / 2;
	const shins = addPart(seated, new THREE.CylinderGeometry(SIT_LEG_R * 0.85, SIT_LEG_R * 0.85, 1, 20), material, [0, 0, SIT_KNEE]);
	const pose = (posture = "stand", lift = 0) => {
		const sit = posture === "sit", lie = posture === "lie", hang = sit && lift > HANG;
		standing.visible = !sit; seated.visible = sit; shins.visible = hang;
		if (hang) { shins.scale.set(1, lift + SIT_LEG_R, 1); shins.position.y = (SIT_LEG_R - lift) / 2; }
		turn.position.set(0, lie ? BODY_RADIUS : 0, 0);
		turn.rotation.set(lie ? -Math.PI / 2 : 0, 0, 0);
	};
	return { root, pose };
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
	const figure = useMemo(() => buildFigure(new THREE.MeshStandardMaterial({
		color: tint ?? defaultCharacterTint({ model: "proxy-figure" }, 0),
		roughness: 0.66,
		metalness: 0,
		envMapIntensity: 0.35,
	})), [tint]);
	const lift = Math.max(0, (position?.[1] ?? 0) / (scale || 1));
	figure.pose(posture, lift);
	// the export poses the figure per frame through this (App.jsx); its y is the figure's height in world metres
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
			rotation={[0, proxyYaw(rot, posture), 0]}
			scale={scale}
			userData={pickId ? { characterPick: pickId, selected: !!selected, poseProxy } : { poseProxy }}
		>
			<primitive object={figure.root} />
		</group>
	);
});
