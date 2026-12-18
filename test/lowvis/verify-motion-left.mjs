#!/usr/bin/env node
// What a motion writer leaves the next writer of that motion (bin/agent/motion-left.mjs): its report and its missing
// field (harness.mjs), each at most 1,200 characters with the cut said; the first message's text is no design it left.
// A take saved before keeps what it left then (its design, a report with its Missing line) and is told as it was kept.
import assert from "node:assert/strict";
import { leftOf, leftText } from "../../bin/agent/motion-left.mjs";

assert.equal((await leftOf({})), null, "a run that wrote neither leaves nothing");
assert.equal(leftText(null), "");
assert.deepEqual((await leftOf({ design: "  phases: walk f0-100  ", report: "Done." })), { report: "Done." }, "the first message's text is not kept as a design");
assert.deepEqual((await leftOf({ report: " Done. ", missing: " none " })), { report: "Done.", missing: "none" });
const long = (await leftOf({ report: "x".repeat(1500), missing: "m".repeat(1300) }));
assert.equal(long.report, `${"x".repeat(1200)} [cut: 300 more characters not kept]`, "the cut says how much");
assert.equal(long.missing, `${"m".repeat(1200)} [cut: 100 more characters not kept]`);
assert.ok(leftText((await leftOf({ report: "r".repeat(9000), missing: "m".repeat(9000) }))).length <= 104 + 2 * (45 + 1200 + 40), "the paragraph is bounded");
assert.equal((await leftOf({ design: " ", report: null, missing: null })), null);
assert.deepEqual((await leftOf({ report: "Done.\nMissing: the fingers", missing: "the fingers" })), { report: "Done.\nMissing: the fingers" }, "a report that has its own Missing line: not kept a second time");
assert.deepEqual((await leftOf({ report: `${"x".repeat(1300)}\nMissing: the fingers`, missing: "the fingers" })), { report: `${"x".repeat(1200)} [cut: 121 more characters not kept]`, missing: "the fingers" }, "a report whose Missing line the cut took: the field stays");
assert.equal(leftText({ report: "R", missing: "M" }), "What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):\nits report: R\nwhat it said the engine could not express: M");
assert.equal(leftText({ design: "D", report: "R\nMissing: none" }), "What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):\nits design: D\nits report: R\nMissing: none", "a take saved before: told as it was kept");
console.log("PASS verify-motion-left");
