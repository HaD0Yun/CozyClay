// The capsule figure's three.js parts and how a placement turns and poses them, shared by the stage
// (proxy-figure.jsx) and the export's per-frame placement (App.jsx), so both draw the same figure from the same numbers.
import * as THREE from "three";
import {
	PROXY_BODY_HEIGHT as BODY_HEIGHT, PROXY_BODY_RADIUS as BODY_RADIUS, PROXY_HEAD_LIFT,
	PROXY_HEAD_RADIUS as HEAD_RADIUS, PROXY_HIP_HEIGHT, PROXY_SIT_LEG_REACH, PROXY_SIT_TORSO_HEIGHT,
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

/** The figure's turn about Y in radians: rot 0 faces +Z, positive turns toward +X, in every posture. */
export function proxyYaw(rot) {
	return ((Number.isFinite(rot) ? rot : 0) * Math.PI) / 180;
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
 * frame as the stage does per render. `parts` names the meshes, for reading where the drawn body is.
 */
export function buildProxyFigure(material) {
	const root = new THREE.Group(), turn = new THREE.Group(), standing = new THREE.Group(), seated = new THREE.Group();
	root.add(turn); turn.add(standing, seated);
	const body = addPart(standing, new THREE.CapsuleGeometry(BODY_RADIUS, BODY_HEIGHT - BODY_RADIUS * 2, 12, 20), material, [0, BODY_HEIGHT / 2, 0]);
	const head = addPart(standing, new THREE.SphereGeometry(HEAD_RADIUS, 16, 12), material, [0, BODY_HEIGHT + PROXY_HEAD_LIFT, 0]);
	// Seated (box previs): the pin is the hips; the torso leans its back toward the seat's back, slimmer than the
	// standing body so it fits a chair, the thighs run forward to the knees and the lower legs hang from them.
	const torso = addPart(seated, new THREE.CapsuleGeometry(SIT_TORSO_R, PROXY_SIT_TORSO_HEIGHT - SIT_TORSO_R * 2, 12, 20), material, [0, PROXY_SIT_TORSO_HEIGHT / 2, SIT_BACK]);
	const seatedHead = addPart(seated, new THREE.SphereGeometry(HEAD_RADIUS, 16, 12), material, [0, PROXY_SIT_TORSO_HEIGHT + PROXY_HEAD_LIFT, SIT_BACK]);
	const thighs = addPart(seated, new THREE.CapsuleGeometry(SIT_LEG_R, SIT_KNEE - SIT_BACK, 12, 20), material, [0, SIT_LEG_R, (SIT_KNEE + SIT_BACK) / 2]);
	thighs.rotation.x = Math.PI / 2;
	const shins = addPart(seated, new THREE.CylinderGeometry(SIT_LEG_R * 0.85, SIT_LEG_R * 0.85, 1, 20), material, [0, 0, SIT_KNEE]);
	const pose = (posture = "stand", lift = 0) => {
		const sit = posture === "sit", lie = posture === "lie", hang = sit && lift > HANG;
		standing.visible = !sit; seated.visible = sit; shins.visible = hang;
		if (hang) { shins.scale.set(1, lift + SIT_LEG_R, 1); shins.position.y = (SIT_LEG_R - lift) / 2; }
		// Lying (proxy-figure-shape.js): the standing parts turned onto their back, head toward -z, moved so the hips
		// (PROXY_HIP_HEIGHT up the standing body) are on the pin and the body's axis is one radius over it.
		turn.position.set(0, lie ? BODY_RADIUS : 0, lie ? PROXY_HIP_HEIGHT : 0);
		turn.rotation.set(lie ? -Math.PI / 2 : 0, 0, 0);
	};
	return { root, pose, parts: { body, head, torso, seatedHead, thighs, shins } };
}

/**
 * Place a drawn figure's node (the group holding buildProxyFigure's root) at a sampled placement { x, y, z, rot, posture }:
 * the export's per-frame write (App.jsx). The whole turn is set, never only rotation.y: three keeps a node's Euler
 * angles from its quaternion, and a quaternion turned past 90 degrees reads back as (180, 180 - yaw, 180) degrees, so
 * writing y alone over it draws the figure mirrored front to back (rot 0 and 180 swapped, +-90 unchanged).
 */
export function placeProxyFigure(node, placement, fallbackY = 0) {
	const y = Number.isFinite(placement.y) ? placement.y : fallbackY;
	node.position.set(placement.x, y, placement.z);
	node.rotation.set(0, proxyYaw(placement.rot), 0);
	node.userData.poseProxy?.(placement.posture, y); // its posture and height on this frame (box previs)
	node.updateMatrixWorld(true);
	return y;
}
