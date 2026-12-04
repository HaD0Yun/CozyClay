#!/usr/bin/env node
// The way a capsule figure is DRAWN facing, read from the three.js objects the stage and the export build, against the
// saved facing (rot or a pin's heading: 0 faces +Z, positive turns toward +X). Seated: hips to knees. Lying: head to feet.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as THREE from "three";
import { buildProxyFigure, placeProxyFigure, proxyYaw } from "../src/proxy-figure-parts.js";
import { PROXY_BODY_HEIGHT, PROXY_BODY_RADIUS, PROXY_HIP_HEIGHT } from "../src/proxy-figure-shape.js";
import { placementAt } from "../src/root-path.js";

const ROTS = [0, 90, -90, 180, -180];
const world = mesh => mesh.getWorldPosition(new THREE.Vector3());
const flat = v => { const n = Math.hypot(v.x, v.z); return { x: v.x / n, z: v.z / n }; };

/** The drawn front (unit, on the floor) and the drawn hips of a figure as its meshes stand in the world now. */
function drawn(figure, posture) {
	const { torso, shins, head, body } = figure.parts;
	if (posture === "sit") return { front: flat(world(shins).sub(world(torso))), hips: figure.root.parent.getWorldPosition(new THREE.Vector3()) };
	// lying: the hips are PROXY_HIP_HEIGHT up the standing body from its feet (the body capsule's centre is half its height up)
	const hips = body.localToWorld(new THREE.Vector3(0, PROXY_HIP_HEIGHT - PROXY_BODY_HEIGHT / 2, 0));
	return { front: flat(world(body).sub(world(head))), hips };
}
function angleOff(front, rot) {
	const want = { x: Math.sin(rot * Math.PI / 180), z: Math.cos(rot * Math.PI / 180) };
	return Math.acos(Math.max(-1, Math.min(1, front.x * want.x + front.z * want.z))) * 180 / Math.PI;
}

function figureNode(scale = 1) {
	const figure = buildProxyFigure(new THREE.MeshBasicMaterial());
	const node = new THREE.Group();
	node.add(figure.root);
	node.scale.setScalar(scale);
	node.userData.poseProxy = (posture, y = 0) => figure.pose(posture, Math.max(0, y / scale)); // as proxy-figure.jsx gives it
	return { figure, node };
}

// The stage (proxy-figure.jsx): r3f writes the group's props, position and rotation={[0, proxyYaw(rot), 0]}, whole.
const jsx = readFileSync(new URL("../src/proxy-figure.jsx", import.meta.url), "utf8");
assert.match(jsx, /rotation=\{\[0, proxyYaw\(rot\), 0\]\}/, "the stage turns the figure by proxyYaw(rot) about Y only");
function stage(entry, frame) {
	const placement = placementAt(entry, frame);
	const { figure, node } = figureNode(entry.scale ?? 1);
	node.position.fromArray([placement.x, placement.y ?? 0, placement.z]);
	node.rotation.fromArray([0, proxyYaw(placement.rot), 0]); // r3f applyProps: an array prop on an Euler is fromArray
	figure.pose(placement.posture, Math.max(0, (placement.y ?? 0) / (entry.scale ?? 1)));
	node.updateMatrixWorld(true);
	return { placement, ...drawn(figure, placement.posture), figure, node };
}

// The export (App.jsx withExportFrame): per frame placeProxyFigure on the stage's node, then the stage's transform is put
// back by quaternion; the next frame places it again over that restored node.
const app = readFileSync(new URL("../src/App.jsx", import.meta.url), "utf8");
const exportLoop = app.slice(app.indexOf("function withExportFrame("), app.indexOf("function withExportFrame(") + 4000);
assert.match(exportLoop, /placeProxyFigure\(node, placement, entry\.y \?\? 0\)/, "the export places each capsule figure through placeProxyFigure");
assert.doesNotMatch(exportLoop, /node\.rotation\.y\s*=/, "the export never writes only rotation.y");
assert.match(exportLoop, /node\.quaternion\.copy\(quaternion\)/, "the export restores the stage's turn by quaternion between frames");

let checked = 0;
for (const posture of ["sit", "lie"]) {
	for (const rot of ROTS) {
		// facing saved as the base rot (no pins: meeting) and as a pin's heading (hostel, a pin after lying)
		const base = { id: "p", model: "proxy-figure", x: 1, y: posture === "sit" ? 0.49 : 0.68, z: -2, rot, posture, scale: 1 };
		const pinned = { ...base, rot: 30, posture: "lie", layer: { waypoints: [{ frame: 40, x: 1.2, z: -2.3, posture, y: base.y, heading: rot }] } };
		for (const [entry, frame] of [[base, 24], [pinned, 60]]) {
			const seen = stage(entry, frame);
			assert.equal(seen.placement.rot, rot);
			assert.ok(angleOff(seen.front, rot) < 0.5, `stage ${posture} rot ${rot}: drawn front ${JSON.stringify(seen.front)}`);
			// the pin is the hips in both postures (lying: on the axis, one body radius over the surface)
			const hipsY = entry.y + (posture === "lie" ? PROXY_BODY_RADIUS : 0);
			assert.ok(Math.hypot(seen.hips.x - seen.placement.x, seen.hips.y - hipsY, seen.hips.z - seen.placement.z) < 1e-6,
				`stage ${posture}: the pin is the hips (${seen.hips.toArray()})`);
			// the export over a stage node left in every other turn, frame after frame
			for (const stageRot of ROTS) {
				const { node, figure } = stage({ ...base, rot: stageRot }, 24);
				const restore = node.quaternion.clone();
				for (let pass = 0; pass < 3; pass++) {
					placeProxyFigure(node, placementAt(entry, frame), entry.y);
					const got = drawn(figure, posture);
					assert.ok(angleOff(got.front, rot) < 0.5, `export ${posture} rot ${rot} over stage rot ${stageRot}, pass ${pass}: ${JSON.stringify(got.front)}`);
					node.quaternion.copy(restore); // App.jsx finally: the stage's transform back
					node.updateMatrixWorld(true);
					checked++;
				}
			}
		}
	}
}
console.log(`PASS drawn front = saved facing for sit (hips to knees) and lie (head to feet), rot/heading ${ROTS.join(", ")}, stage and export (${checked} export frames)`);

// The cause of the reversed figures (R5), kept as a check of the explanation: writing only rotation.y over a node whose
// quaternion was restored from a turn past 90 degrees keeps Euler x and z at 180 and draws yaw 180 - rot.
{
	const { node, figure } = stage({ id: "p", model: "proxy-figure", x: 0, y: 0.49, z: 1.7, rot: -180, posture: "sit" }, 24);
	const restore = node.quaternion.clone();
	node.quaternion.copy(restore);
	assert.ok(Math.abs(Math.abs(node.rotation.x) - Math.PI) < 1e-6 && Math.abs(Math.abs(node.rotation.z) - Math.PI) < 1e-6, `restored Euler ${node.rotation.toArray()}`);
	node.rotation.y = proxyYaw(-180); // the old export write (App.jsx before this fix)
	node.updateMatrixWorld(true);
	assert.ok(angleOff(drawn(figure, "sit").front, 0) < 0.5, "the old write drew rot -180 facing +Z (meeting, end seat)");
	for (const rot of [90, -90]) {
		node.quaternion.copy(restore); node.rotation.y = proxyYaw(rot); node.updateMatrixWorld(true);
		assert.ok(angleOff(drawn(figure, "sit").front, rot) < 0.5, `the old write kept rot ${rot} right (meeting side rows)`);
	}
	console.log("PASS cause reproduced: rotation.y written alone over a restored quaternion past 90 degrees mirrors 0 and 180, keeps +-90");
}
