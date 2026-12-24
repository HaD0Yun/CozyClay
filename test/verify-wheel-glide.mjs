// A wheel's notches are travelled over the frames after them: all of it, in a short time, with no jump.
import assert from "node:assert/strict";
import * as THREE from "three";
import { createWheelGlide, glideCamera } from "../src/scene-node/wheel-glide.js";

const FRAME = 1 / 60;
const glide = createWheelGlide(0.002);
assert.equal(glide.step(FRAME), 0, "nothing to travel");
glide.push(0.16);
let sum = 0, frames = 0, biggest = 0;
while (glide.moving()) { const share = glide.step(FRAME); sum += share; biggest = Math.max(biggest, share); frames++; assert.ok(frames < 60, "the glide ends"); }
assert.ok(Math.abs(sum - 0.16) < 1e-12, "a notch goes exactly as far as it did");
assert.ok(biggest < 0.16 / 3 && frames * FRAME < 0.4, `it is eased, and over quickly: ${frames} frames, ${biggest}`);
glide.push(1); glide.push(-1);
assert.equal(glide.moving(), false, "a turn back takes back what is left");
glide.push(1);
assert.ok(glide.step(30) < 0.6, "the pause before the first frame is not travelled at once");
glide.stop();
assert.equal(glide.moving(), false);

const camera = new THREE.PerspectiveCamera(), dolly = createWheelGlide(0.002);
let drawn = 0;
const frame = () => glideCamera(camera, dolly, FRAME, new THREE.Vector3(0, 0, -1), () => { drawn++; });
assert.equal(frame(), false);
assert.equal(drawn, 0, "a standing camera asks for no frames");
dolly.push(0.5);
while (frame()) assert.equal(camera.userData.gliding, true, "the renderer sees a moving view");
assert.ok(Math.abs(camera.position.z + 0.5) < 1e-9);
assert.equal(camera.userData.gliding, false, "and then one that stands");
const asked = drawn;
frame();
assert.equal(drawn, asked, "after its last whole frame it rests");
console.log("wheel glide PASS");
