#!/usr/bin/env node
// Timeline interactions. Key and cut edits also run against a live document in verify-scene-session.
import { readFileSync } from "node:fs";

let failures = 0;
function expect(name, condition) {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}`);
	if (!condition) failures += 1;
}

const app = readFileSync(new URL("../src/scene-node/SceneCameras.jsx", import.meta.url), "utf8")
	+ readFileSync(new URL("../src/shell/BottomDock.jsx", import.meta.url), "utf8")
	+ readFileSync(new URL("../src/stage-canvas-rigs.jsx", import.meta.url), "utf8")
	// the per-shot follow/rail tracks the app plays
	+ readFileSync(new URL("../src/camera-direction.js", import.meta.url), "utf8");
const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
const v2Css = readFileSync(new URL("../src/motion/timeline.css", import.meta.url), "utf8");
const timeline = readFileSync(new URL("../src/motion/timeline.jsx", import.meta.url), "utf8");
const camMove = readFileSync(new URL("../src/camera-move.js", import.meta.url), "utf8");
expect("timeline has one combined Shot/Camera track", timeline.includes('const SHOTS_LANE = "Shots";') && !timeline.includes('const CAMERA_LANE = "Camera";') && !timeline.includes('"Camera",'));
expect("v2 sequencer root and scoped stylesheet are wired", timeline.includes('className={"timeline v2-sequencer"') && timeline.includes('import "./timeline.css";') && v2Css.includes('.v2-sequencer .tl-head') && v2Css.includes('var(--select, #e8a33d)'));
expect("ruler labels step in 10-frame units", timeline.includes("const LABEL_STEPS = [10, 20, 50, 100, 200, 500, 1000];"));
expect("lane gridlines ride one 10-frame cadence", timeline.includes("const GRID_STEP_FRAMES = 10;") && timeline.includes("f += GRID_STEP_FRAMES"));
expect("gridlines render from the ruler's framePct", timeline.includes('className="tl-grid"') && timeline.includes('style={{ "--tl-f": framePct(f, displayFrameCount) }}'));
expect("the take strip and markers share one frame scale", timeline.includes("shotBlockGeometry(shots, index, frameCount, displayFrameCount)") && timeline.includes("framePct(frame, displayFrameCount)"));

expect("camera keys render as dots, not a chip", timeline.includes('className="tl-marker cam"') && !timeline.includes("tl-chip camera"));
expect("block key strip keys framing while a dedicated crane graph authors Rail points", timeline.includes("handlers.current.onCameraKeyframeAdd?.(target, shot.id)") && timeline.includes("onCranePointAdd?.(t, shot.id)") && timeline.includes('className="tl-crane-editor"') && app.includes("onCameraKeyframeAdd={addCameraKeyframe}"));
expect("key strip is a crosshair affordance", css.includes(".tl-shot-key-surface") && css.includes("cursor: crosshair"));
expect("dot click jumps the playhead and selects the camera", timeline.includes("handlers.current.onScrub?.(key.frame)") && timeline.includes("handlers.current.onCameraMoveSelect?.();"));
expect("interpolation samples keys segment by segment", camMove.includes("export function cameraMoveAt") && camMove.includes("interpolateFraming(a.framing, b.framing, anchor"));
expect("playback and follow sample camera keys through the pure frame sampler", app.includes("keys={cameraKeys}") && app.includes("sampleAt(scene, sampledShot, frame).camera"));
expect("lane gridlines are frame-based, not width-based", css.includes(".tl-grid {") && !css.includes("100% / 23"));
expect("the Rail Follow ribbon is gone; the crane height editor owns the card interaction", timeline.includes("shot.camera?.railFollow") && timeline.includes('className="tl-crane-editor"') && timeline.includes('className="tl-crane-editor-hit"') && !timeline.includes('className="tl-crane-strip"') && !timeline.includes('className={"tl-rail"') && !timeline.includes("name === CAMERA_LANE"));
expect("no ribbon editing gestures survive in the timeline", !["beginRailMove", "beginRailResize", "onRailKeyDown", "railDragRef"].some((name) => timeline.includes(name)));
expect("the rail schedule model still resolves per shot in the app", app.includes("resolveRailSchedule({ railFollow: camera.railFollow"));
expect("Rail range playback is resolved per shot", app.includes("resolveRailSchedule({ railFollow: camera.railFollow") && app.includes("subjectSlice.slice(schedule.startFrame, schedule.endFrame + 1)"));
expect("the crane graph itself selects, adds, and vertically drags height points", timeline.includes("function CraneHeightEditor") && timeline.includes("onSelect?.(nearest.index)") && timeline.includes("onChangePoints?.(drag.points)") && timeline.includes("onAddPoint?.(drag.addAt)"));
expect(
	"authoring a crane point shows it: the box switches to the curve it just edited",
	// the box draws one curve at a time, so adding a crane point while it drew
	// SPEED put the new point where the card could not draw it — it appeared in
	// the scene and nowhere near the hand that placed it
	timeline.includes('setCameraCurve("height");') &&
	timeline.indexOf('setCameraCurve("height");') < timeline.indexOf("onCranePointAdd?.(t, shot.id);"),
);
expect(
	"the crane line is sampled from the model that flies the camera",
	// craneHeightAt runs a monotone cubic; straight segments drew a motion the
	// rig never performs
	timeline.includes("function craneCurvePath(points, xFor, yFor)") &&
	timeline.includes("craneHeightAt(crane, t)") &&
	timeline.includes('import { buildRail, craneHeightAt } from "../camera-follow.js";') &&
	!timeline.includes('<polyline className="tl-crane-line"'),
);
expect(
	"curves drag at a fixed rate, not at the surface's height",
	// a curve inside a 39px Shot box mapped its whole range onto 39px, so a
	// twitch swung it a quarter of the way; the drag is units-per-pixel now,
	// and the height axis is frozen for the gesture so the scale cannot feed back
	timeline.includes("const DRAG_TRAVEL_PX = 220;") &&
	timeline.includes("const FINE_DRAG_FACTOR = 0.25;") &&
	timeline.includes("function dragValue(start, event, unitsPerPx)") &&
	timeline.includes("event.shiftKey ? FINE_DRAG_FACTOR : 1") &&
	timeline.includes("yMax / DRAG_TRAVEL_PX") &&
	timeline.includes("maxHeight / DRAG_TRAVEL_PX") &&
	timeline.includes("const maxHeight = heldScale ??"),
);

expect(
	"unified lane renders exactly one block from each shot geometry",
	timeline.includes("name === SHOTS_LANE && shots.map((shot, index)") &&
	timeline.includes("shotBlockGeometry(shots, index, frameCount, displayFrameCount)"),
);
expect(
	"camera editor emits shot-camera patches without owning global state",
	timeline.includes("handlers.current.onCameraBlockChange?.(patch)") &&
	!timeline.includes("localStorage") && !timeline.includes("setFollowCam"),
);
expect(
	"key dots remain overlaid above unified blocks and draggable",
	css.includes(".tl-marker.cam {") && css.includes("z-index: 5") &&
	timeline.includes("onPointerMove={moveCameraKeyDrag}"),
);

if (failures) process.exit(1);
console.log("all timeline camera checks PASS");
