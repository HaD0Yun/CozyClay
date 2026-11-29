#!/usr/bin/env node
// What a motion writer leaves the next writer of that motion (bin/agent/motion-left.mjs): its design and report, each at
// most 1,200 characters with the cut said, the report's Missing line (and an Install line before it) always whole.
import assert from "node:assert/strict";
import { leftOf, leftText } from "../../bin/agent/motion-left.mjs";

assert.equal(leftOf({}), null, "a run that wrote neither leaves nothing");
assert.equal(leftText(null), "");
assert.deepEqual(leftOf({ design: "  phases: walk f0-100  ", report: "Done.\nMissing: none" }), { design: "phases: walk f0-100", report: "Done.\nMissing: none" });
const long = `${"x".repeat(1500)}\n\nMissing: the fingers do not move.`, got = leftOf({ report: long }).report;
assert.ok(got.endsWith("not kept]\nMissing: the fingers do not move."), got.slice(-120));
assert.ok(got.length <= 1200 + 60, `bounded: ${got.length}`);
assert.match(got, /\[cut: 335 more characters not kept\]/, "the cut says how much: 1,500 less the room the Missing line leaves");
const no = leftOf({ report: `${"y".repeat(1300)}\nInstall: no, the arm passes through the wall\nMissing: a wall the hand stops at` }).report;
assert.ok(no.endsWith("\nInstall: no, the arm passes through the wall\nMissing: a wall the hand stops at"), "an Install line stays with it");
assert.equal(leftOf({ design: "d".repeat(1250) }).design, `${"d".repeat(1200)} [cut: 50 more characters not kept]`);
// the bound holds for any text: a Missing line longer than the bound is cut too, with the cut said, and the text before it gives way first
const wide = leftOf({ report: `Done.\nMissing: ${"m".repeat(3000)}` }).report;
assert.equal(wide, `[cut: 5 more characters not kept]\nMissing: ${"m".repeat(1191)} [cut: 1809 more characters not kept]`);
assert.ok(leftText(leftOf({ design: "d".repeat(9000), report: `${"r".repeat(9000)}\nMissing: ${"m".repeat(9000)}` })).length <= 104 + 2 * (13 + 1200 + 2 * 40), "the paragraph is bounded");
assert.equal(leftOf({ report: "Missing: none" }).report, "Missing: none"); assert.equal(leftOf({ design: " ", report: null }), null);
assert.equal(leftText({ design: "D", report: "R" }),"What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):\nits design: D\nits report: R");
console.log("PASS verify-motion-left");
