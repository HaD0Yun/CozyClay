#!/usr/bin/env node
// The slab look (src/lowvis/looks/slab.js): one upright box over the body.
//  1. standing with the arms down: the box stands within 2 cm of the cube look's height, measured the same way
//     (three.js bounds, as test/lowvis/verify-look-body.mjs), its bottom on the floor
//  2. sitting (the simple engine's sit demo, seated): the top is lower than standing
//  3. a body turned about Y: the box turns with it, same size
//  4. arms out (the T-pose): slab-core (no arms) is narrower than slab
//  5. one mesh, one material
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as THREE from "three";
import { LOOKS } from "../../src/lowvis/looks/index.js";
import { JOINT_COUNT, REST, qMul, qRotate, qAxisAngle } from "../../src/lowvis/rig17.js";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";

const drawn = (name, pos, quat, frame = 0) => {
	const look = LOOKS[name]({ tint: "#88aacc" });
	look.setPose(pos, quat, frame);
	look.object3D.updateMatrixWorld(true);
	const mesh = look.object3D.children[0];
	return { look, mesh, bounds: new THREE.Box3().setFromObject(look.object3D) };
};

const stand = buildClip({ demo: "stand", a: [] }, { frames: 2, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] }).clip.characters[0];

// --- 1: standing height ---
const cubeTop = drawn("cube", stand.pos, stand.quat).bounds.max.y;
const up = drawn("slab", stand.pos, stand.quat);
assert.ok(Math.abs(up.bounds.max.y - cubeTop) < 0.02, `slab stands ${up.bounds.max.y.toFixed(4)} m, the cube look ${cubeTop.toFixed(4)} m`);
assert.ok(Math.abs(up.bounds.min.y) < 0.005, `its bottom is on the floor (${up.bounds.min.y.toFixed(4)})`);
assert.ok(Math.abs(up.mesh.rotation.y) < 1e-3, "a body facing +Z: the box is not turned");
console.log(`ok standing: slab ${up.bounds.max.y.toFixed(4)} m, cube ${cubeTop.toFixed(4)} m`);

// --- 2: sitting ---
const sit = JSON.parse(readFileSync(new URL("../../public/lowvis/clips/simple/sit.json", import.meta.url), "utf8")).characters[0];
const seated = drawn("slab", sit.pos, sit.quat, 140);
assert.ok(seated.bounds.max.y < up.bounds.max.y - 0.3, `seated top ${seated.bounds.max.y.toFixed(3)} m is well under the standing ${up.bounds.max.y.toFixed(3)} m`);
assert.ok(seated.mesh.scale.z > up.mesh.scale.z + 0.2, `and deeper (${seated.mesh.scale.z.toFixed(3)} against ${up.mesh.scale.z.toFixed(3)} m): the thighs reach forward`);
console.log(`ok sitting: top ${seated.bounds.max.y.toFixed(3)} m, depth ${seated.mesh.scale.z.toFixed(3)} m`);

// --- 3: a turned body ---
const turn = (pos, quat, yaw) => {
	const r = qAxisAngle([0, 1, 0], yaw), p = new Float32Array(JOINT_COUNT * 3), q = new Float32Array(JOINT_COUNT * 4);
	for (let j = 0; j < JOINT_COUNT; j++) {
		p.set(qRotate(r, [pos[j * 3], pos[j * 3 + 1], pos[j * 3 + 2]]), j * 3);
		q.set(qMul(r, [quat[j * 4], quat[j * 4 + 1], quat[j * 4 + 2], quat[j * 4 + 3]]), j * 4);
	}
	return [p, q];
};
for (const deg of [35, 90, -120]) {
	const yaw = (deg * Math.PI) / 180, turned = drawn("slab", ...turn(stand.pos, stand.quat, yaw));
	const d = Math.atan2(Math.sin(turned.mesh.rotation.y - yaw), Math.cos(turned.mesh.rotation.y - yaw));
	assert.ok(Math.abs(d) < 1e-3, `turned ${deg}: the box turns ${(turned.mesh.rotation.y * 180 / Math.PI).toFixed(2)} deg`);
	turned.mesh.scale.toArray().forEach((v, k) => assert.ok(Math.abs(v - up.mesh.scale.getComponent(k)) < 1e-4, `turned ${deg}: same size on axis ${k}`));
	const at = new THREE.Vector3().fromArray(qRotate(qAxisAngle([0, 1, 0], yaw), up.mesh.position.toArray()));
	assert.ok(turned.mesh.position.distanceTo(at) < 1e-4, `turned ${deg}: the box's centre turns with the body`);
}
console.log("ok turned: the box turns with the body and keeps its size");

// --- 4: arms out ---
const tpose = [new Float32Array(REST.flat()), new Float32Array(REST.flatMap(() => [0, 0, 0, 1]))];
const wide = drawn("slab", ...tpose).mesh.scale.x, core = drawn("slab-core", ...tpose).mesh.scale.x;
assert.ok(wide > 1.5 && core < 0.5 && core < wide, `T-pose: slab ${wide.toFixed(3)} m wide, slab-core ${core.toFixed(3)} m`);
const coreDown = drawn("slab-core", stand.pos, stand.quat).mesh.scale.x;
assert.ok(coreDown <= up.mesh.scale.x + 1e-6, `arms down: slab-core ${coreDown.toFixed(3)} m, slab ${up.mesh.scale.x.toFixed(3)} m`);
console.log(`ok arms: T-pose slab ${wide.toFixed(3)} m, slab-core ${core.toFixed(3)} m wide`);

// --- 5: one box ---
{
	const meshes = [];
	up.look.object3D.traverse(o => o.isMesh && meshes.push(o));
	assert.equal(meshes.length, 1, "one mesh");
	assert.equal(meshes[0].material.color.getHexString(), "88aacc", "in the tint");
	assert.equal(LOOKS.slab({ tint: "#88aacc", colour: "#112233" }).object3D.children[0].material.color.getHexString(), "112233", "or the character's own colour");
}
console.log("PASS verify-look-slab");
