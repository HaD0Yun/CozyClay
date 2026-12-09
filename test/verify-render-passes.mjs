#!/usr/bin/env node
// Depth/normal passes (#165): their names and the depth ramp's curve. The passes themselves are drawn by the kernel
// (crate cc-gpu, passes.rs; src/kernel/capture-kernel.js).
import assert from "node:assert/strict";
import { passFileName, PASS_KINDS, depthGrey } from "../src/render-passes.js";

assert.equal(depthGrey(0.1, 0.1, 40, "inverse"), 1, "the near end of the nearness curve is white");
assert.equal(depthGrey(40, 0.1, 40, "inverse"), 0, "the far end of the nearness curve is black");
assert.equal(depthGrey(80, 0.1, 40, "inverse"), 0, "past the far end stays black");
assert.ok(depthGrey(0.2, 0.1, 40, "inverse") < depthGrey(0.2, 0.1, 40), "nearness falls faster than metres close in");
assert.equal(depthGrey(20.05, 0.1, 40), 0.5, "the middle of the linear ramp is mid grey");
assert.equal(passFileName("depth"), "blocking-frame-depth.png");
assert.equal(passFileName("normal"), "blocking-frame-normal.png");
assert.throws(() => passFileName("albedo"), /Unknown render pass: albedo/, "an unknown pass is a hard error, not a mystery file name");
assert.deepEqual(PASS_KINDS, ["depth", "normal"]);
console.log("PASS render passes: file names for depth and normal, unknown kinds rejected");

console.log("all render pass checks PASS");
