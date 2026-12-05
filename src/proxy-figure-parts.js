// The box person's three.js part and how a placement turns and poses it, shared by the stage (proxy-figure.jsx) and the
// export's per-frame placement (App.jsx), so both draw the same box from the same numbers (proxy-figure-shape.js).
import * as THREE from "three";
import { boxPersonBox } from "./proxy-figure-shape.js";

/** The figure's turn about Y in radians: rot 0 faces +Z, positive turns toward +X, in every posture. */
export function proxyYaw(rot) {
	return ((Number.isFinite(rot) ? rot : 0) * Math.PI) / 180;
}

/**
 * The box person: one unit box that pose(posture) stretches and moves to that posture's box, with no new geometry, so
 * the export can pose it per frame as the stage does per render. `parts.body` is the mesh, for reading where it is drawn.
 */
export function buildProxyFigure(material) {
	const root = new THREE.Group();
	const body = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), material);
	body.castShadow = true;
	body.receiveShadow = true;
	body.frustumCulled = false;
	root.add(body);
	const pose = (posture = "stand") => {
		const { min, max } = boxPersonBox(posture);
		body.scale.set(max[0] - min[0], max[1] - min[1], max[2] - min[2]);
		body.position.set((max[0] + min[0]) / 2, (max[1] + min[1]) / 2, (max[2] + min[2]) / 2);
	};
	pose("stand");
	return { root, pose, parts: { body } };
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
	node.userData.poseProxy?.(placement.posture, y); // its posture on this frame (box previs)
	node.updateMatrixWorld(true);
	return y;
}
