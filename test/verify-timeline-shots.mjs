#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { shotBlockGeometry } from "../src/motion/timeline-coordinates.js";

const shots = [
	{ id: "a", name: "Wide", startFrame: 10, endFrame: 29 },
	{ id: "b", name: "Medium", startFrame: 40, endFrame: 59 },
	{ id: "c", name: "Close", startFrame: 70, endFrame: 79 },
];
assert.deepEqual(shotBlockGeometry(shots, 0, 100), { startFrame: 10, endFrame: 29, startPct: 10 / 99, endPct: 29 / 99 });
assert.deepEqual(shotBlockGeometry(shots, 1, 100), { startFrame: 40, endFrame: 59, startPct: 40 / 99, endPct: 59 / 99 });
assert.deepEqual(shotBlockGeometry(shots, 2, 100), { startFrame: 70, endFrame: 79, startPct: 70 / 99, endPct: 79 / 99 });
assert.equal(shotBlockGeometry(shots, 5, 100), null);

const timeline = readFileSync(new URL("../src/motion/timeline.jsx", import.meta.url), "utf8");
const app = readFileSync(new URL("../src/shell/BottomDock.jsx", import.meta.url), "utf8");
const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
const v2Css = readFileSync(new URL("../src/motion/timeline.css", import.meta.url), "utf8");
assert.ok(timeline.includes('const SHOTS_LANE = "Shots"'));
assert.ok(timeline.includes('className={"timeline v2-sequencer"'));
assert.ok(v2Css.includes('--tl-track-tree-width: 190px') && v2Css.includes('--tl-track-row-height: 38px'));
assert.match(v2Css, /\.tl-shot-block\s*\{[^}]*background: var\(--tl-camera-clip/);
assert.match(v2Css, /\.tl-marker\.cam\s*\{[^}]*var\(--tl-camera-clip/);
assert.doesNotMatch(v2Css, /\.tl-motion-clip\b/);
assert.ok(timeline.includes('className={"tl-shot-block"'));
assert.ok(!timeline.includes('className={"tl-camera-block"'));
assert.ok(timeline.includes("onShotBoundaryMove"));
assert.ok(timeline.includes("onShotRename"));
assert.ok(timeline.includes("onShotRemove"));
assert.ok(timeline.includes("onShotDuplicate"));
assert.ok(timeline.includes("onShotCut"));
assert.ok(timeline.includes("onShotSplit"));
assert.ok(timeline.includes('ko("+ Add shot", "+ 샷 추가")'));
assert.ok(timeline.includes('className="tl-shot-empty"'));
assert.ok(timeline.includes('<ShotTitle shot={shot}'));
assert.ok(timeline.includes('className="tl-shot-key-surface"'));
assert.ok(timeline.includes("durationS.toFixed(1)"));
assert.ok(timeline.includes('className="tl-shot-edge end"'));
assert.ok(timeline.includes("onShotMove"));
assert.ok(app.includes("shots={shots}"));
assert.ok(!timeline.includes("disabled={shots.length <= 1}"));
assert.ok(css.includes("width: calc((var(--tl-f-end) - var(--tl-f-start)) * 100%);"));
assert.ok(!css.includes("width: max(8px, calc((var(--tl-f-end) - var(--tl-f-start)) * 100%));"));

const settings = readFileSync(new URL("../src/scene-node/shot-settings.css", import.meta.url), "utf8");
assert.match(timeline, /<ShotActions shot=\{selectedCameraShot\}/);
assert.match(settings, /\.tl-camera-advanced\[popover\][\s\S]*\.scene-shot-actions/);
assert.doesNotMatch(v2Css, /\.tl-shot-actions\b/);
console.log("timeline shots lane verified");
