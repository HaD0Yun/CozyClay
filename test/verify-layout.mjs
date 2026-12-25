#!/usr/bin/env node
import { readFileSync } from "node:fs";
import { MIN_STAGE_WIDTH, clampSidePanelWidth } from "../src/shell/use-workspace.js";

let failures = 0;
function expect(name, condition) {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}`);
	if (!condition) failures += 1;
}

const app = ["scene-node/SceneViewport.jsx", "scene-node/SceneEditor.jsx", "scene-node/SceneCameras.jsx",
	"scene-node/use-controls.js", "shell/BottomDock.jsx", "shell/use-workspace.js", "shell/StudioShell.jsx",
	"shell/StagePlan.jsx", "shell/OutlinerSlot.jsx", "shell/ViewportPanes.jsx", "shell/DetailsSlot.jsx", "shell/TopBar.jsx", "shell/ViewportToolbar.jsx",
	"stage-canvas-rigs.jsx", "viewport-layout-invalidator.jsx", "stage-startup-defaults.js", "stage-characters.jsx"]
	.map(file => readFileSync(new URL("../src/" + file, import.meta.url), "utf8")).join("\n");
const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
const planview = readFileSync(new URL("../src/planview.jsx", import.meta.url), "utf8");
const timeline = readFileSync(new URL("../src/motion/timeline.jsx", import.meta.url), "utf8");
const dualview = readFileSync(new URL("../src/dualview.jsx", import.meta.url), "utf8");
const offscreenExport = readFileSync(new URL("../src/offscreen-export.js", import.meta.url), "utf8");
const ui = readFileSync(new URL("../src/ui.jsx", import.meta.url), "utf8");
expect("workspace layout persists across reloads", app.includes("WORKSPACE_LAYOUT_KEY") && app.includes("localStorage.setItem"));
expect("sidebar width has a pointer resize path", app.includes('beginWorkspaceResize("sidebar"'));
expect("frame monitor height has a pointer resize path", app.includes('beginWorkspaceResize("timeline"'));
expect("inset view has a diagonal resize path", app.includes("beginInsetResize") && app.includes("vp-inset-resize"));
expect("inset view collapses to its tag pill", app.includes("insetCollapsed") && app.includes("vp-inset-caret") && css.includes(".vp-inset.collapsed"));
expect("collapse toggle lives inside the tag strip", !app.includes("vp-inset-collapse\"") && css.includes(".vp-inset-caret"));
expect("the tag drags the inset in both states", app.includes("onPointerDown={beginInsetDrag}"));
expect("inset collapse state persists with the workspace layout", app.includes("insetCollapsed: false") && app.includes("WORKSPACE_LAYOUT_KEY"));
expect("collapsed inset skips its render pass", dualview.includes("insetCollapsed = false") && dualview.includes("const insetOff = insetCollapsed ||") && dualview.includes("if (insetOff) return;"));
expect("resize handle hides while collapsed", app.includes("{!workspaceLayout.insetCollapsed && ("));
expect("resize grip is visible on the clay viewport", css.includes(".vp-inset-resize:before,") && css.includes("rgba(255, 252, 247, .85)"));
const planNavigation = ["plan-navigation.js", "plan-view.js"].map(file => readFileSync(new URL("../src/" + file, import.meta.url), "utf8")).join("\n");
expect("Top-View plan zooms with the wheel over the inset", planNavigation.includes('host.addEventListener("wheel", onWheel, { passive: false })') && planNavigation.includes("glide.push(Math.log(WHEEL_RATE) * -event.deltaY)") && app.includes("onPlanZoom={setPlanZoom}"));
expect("plan zoom persists with the workspace layout", app.includes("planZoom: 1,") && app.includes("WORKSPACE_LAYOUT_KEY"));
expect("zoom shrinks the ortho extent, not the pane", dualview.includes("planZoom = 1") && dualview.includes("applyPlanView(planCam,") && planNavigation.includes("const extent = PLAN_EXTENT / clampZoom(view.zoom)"));
expect("demand loop wakes on mount and model commit", dualview.includes("requestAnimationFrame(() => requestAnimationFrame(invalidate))") && app.includes("const frame = requestAnimationFrame(invalidate);"));
expect("double-click no longer swaps Scene and Top-View", !app.includes('setViewMode((current) => (current === "plan" ? "shot" : "plan"))'));
expect("selected aspect reaches the shot renderer", app.includes("shotAspect={shotOutput.aspect}") && dualview.includes("shotAspect = SHOT_ASPECT") && dualview.includes("fitAspect(mainRect, shotAspect)"));
expect("double-clicking the inset body folds it", app.includes('event.target.closest?.(".vp-inset-tag")') && app.includes("insetCollapsed: !current.insetCollapsed"));
expect("the tag strip works like a foldout header", app.includes("if (!moved && ev.detail <= 1) {") && app.includes("insetToggledAtRef"));
expect("one fold per gesture, even on a double-click", app.includes("if (e.detail > 1) return;") && app.includes("ev.detail <= 1"));
expect("body double-click skips tag-started gestures", app.includes("Date.now() - insetToggledAtRef.current < 450"));
expect("workspace has a dedicated left hierarchy window", app.includes('className="panel hierarchy-left"') && !app.includes("<LibrarySlot />"));
expect("the timeline is permanent", app.includes("<Timeline") && !app.includes("<LibrarySlot") && !app.includes("dock-tab-"));
expect("inspector is always visible beside the scene", app.includes("inspector-sidebar") && !app.includes("rightPanelTab"));
expect("legacy hierarchy/inspector splitter is removed", !app.includes("hierarchy-splitter"));
expect("recording encodes with WebCodecs, explicit timestamps and a fixed frame count", offscreenExport.includes("new VideoEncoderClass") && offscreenExport.includes("timestamp: Math.round(index * frameDurationUs)") && offscreenExport.includes("chunks.length !== range.frameCount"));
expect("recording no longer uses MediaRecorder or a wall-clock capture loop", !app.includes("MediaRecorder") && !offscreenExport.includes("performance.now()") && !app.includes("captureStream"));
expect("timeline cadence and v2 readout expose native preview speed", timeline.includes("fps * playbackSpeed") && timeline.includes('data-testid="sequencer-frame-readout"') && timeline.includes('padStart(4, "0")'));
expect("desktop stage fills the remaining viewport", css.includes("aspect-ratio: auto") && css.includes("height: 100%"));
expect("sidebar width is bounded", css.includes("min-width: 280px") && css.includes("max-width: 50vw"));
expect("timeline height is bounded", css.includes("min-height: 110px") && css.includes("max-height: 58vh"));
expect("posing tools stand in the timeline's one head row and never wrap", timeline.includes("{cameraEditor}\n\t\t\t\t\t\t{poseTools}") && /\.pose-tools \{[^}]*overflow: auto hidden;[\s\S]*?white-space: nowrap/.test(readFileSync(new URL("../src/scene-node/lanes.css", import.meta.url), "utf8")));
{
	// The set is drawn by the scene itself, in its own colours; over it every mark keeps its size on the screen, and is
	// picked by that size, so the board reads the same at any zoom.
	const marks = readFileSync(new URL("../src/plan-marks.jsx", import.meta.url), "utf8");
	expect("Top-View marks keep their size on the screen and draw over the set", marks.includes("ref.current.scale.setScalar(unit)") && marks.includes("depthTest: false"));
	expect("a press takes a mark by its size on the screen", planview.includes("(GRAB_PX * unit) ** 2") && planview.includes("(HANDLE_GRAB_PX * unit) ** 2") && planview.includes("handleDist: HANDLE_PX * unit"));
	expect("Top-View marks each cast member over their real mesh, numbered when there are several", planview.includes("number={characters.length > 1 ? listIndex + 1 : null}") && planview.includes("listIndex === 0 ? SUBJECT_ONE_COLOR : SUBJECT_TWO_COLOR"));
	expect("a turning knob shows only while the pointer is near its mark, or turns it", marks.split("{(near || turning) && <TurnKnob").length === 3 && planview.includes("setNearId(p ? nearestMark(p) : null)") && planview.includes('addEventListener("pointerleave", onLeave)'));
	expect("a thing on a route is marked and picked where it is drawn", planview.includes("drawnObjects.find((object) => object.id === selectedSceneObjectId)") && planview.includes("p.x - grip.origin.away.x"));
	expect("Top-View lays no wash over the props", !planview.includes("OBJECT_COLOR = ") && planview.includes("{picked && <PickedFootprint"));
	expect("Top-View stands on a plain ground, without the set's sky and haze", (dualview.match(/onPlanBackdrop\(scene, \(\) => drawVisibleInset\(planCam/g) ?? []).length === 2);
}
expect(
	"Top-View shows path endpoints and direction while composing a rail",
	planview.includes("function SubjectMovementGuide") &&
	planview.includes("<WayMark board={board} from={start} to={end}") &&
	planview.includes('ko("PATH START", "경로 시작")') &&
	planview.includes('ko("PATH END", "경로 끝")') &&
	planview.includes("point.x.toFixed(1)") &&
	planview.includes('ko("PLAYER STILL", "플레이어 정지")') &&
	planview.includes("(railDraw || cameraRailPoints) && <SubjectMovementGuide"),
);
expect(
	"the head scrub is floored at min with no upper clamp",
	ui.includes("onChange(Math.max(min, drag.base + (e.clientX - drag.x) * step * multiplier));"),
);
expect(
	"a soft-max readout shows the true stored value past the track",
	ui.includes("const shown = softMax ? floored : snapped;"),
);
expect("resize handles opt out on compact layouts", css.includes(".workspace-splitter,") && css.includes("display: none"));
const CSS = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
/** The body of the LAST rule with this exact selector, so later overrides win. */
function readRule(selector) {
  const needle = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp(needle + "\\s*\\{([^}]*)\\}", "g");
  let last = "", m;
  while ((m = re.exec(CSS))) last = m[1];
  return last;
}

/* ---------------------------------------------------- inspector overflow --- */
// The last open section used to carry `flex: 1` — a zero basis that squeezed a
// tall section (the matte editor and its help text) down to whatever space was
// left, where the card's own `overflow: hidden` then cut it off. The scroll
// container above saw nothing to scroll, so the cut text was unreachable.

const lastCardRule = readRule(".inspector-scroll > .card.foldout.open:last-child");
expect(
  "the last inspector section may grow but never shrink below its content",
  /flex:\s*1\s+0\s+auto/.test(lastCardRule),
  lastCardRule,
);
expect(
  "the last inspector section does not clip what it should hand upward",
  /overflow:\s*visible/.test(lastCardRule),
  lastCardRule,
);
// `overflow: auto` is set in the base rule and never revoked, so assert across
// every `.inspector-scroll` block rather than only the last one.
const scrollRules = [...CSS.matchAll(/\.inspector-scroll\s*\{([^}]*)\}/g)].map((m) => m[1]);
expect(
  "the inspector scroll container still owns the scrolling",
  scrollRules.some((body) => /overflow:\s*auto/.test(body)) &&
    !scrollRules.some((body) => /overflow(-y)?:\s*(hidden|clip)/.test(body)),
  scrollRules.join(" | ").slice(0, 200),
);

// No project mode gates the shell any more: no previs mode attribute, badge or storyboard CSS.
const shellSource = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const appSource = shellSource("../src/scene-node/SceneEditor.jsx");
const viewportToolbar = shellSource("../src/shell/ViewportToolbar.jsx");
const topBar = shellSource("../src/shell/TopBar.jsx");
const modeCss = shellSource("../src/shell/mode.css");
expect("the studio root carries no data-previs-mode", !appSource.includes("data-previs-mode"));
expect("the viewport omits the legacy mode strip", !viewportToolbar.includes("vp-mode-toolbar"));
expect("the project head has no mode badge", !topBar.includes("topbar-previs-mode") && !topBar.includes("PrevisModeBadge"));
expect("no storyboard CSS gate is left", !modeCss.includes("data-previs-mode"));

// Add > Camera toasts the shot it made (its name and start frame); a refusal leaves the toast to runStudioAction.
const addCameraShot = readFileSync(new URL("../src/shell/add-camera-shot.js", import.meta.url), "utf8");
expect("Add > Camera toasts the new shot from its receipt", addCameraShot.includes("affectedIds") && addCameraShot.includes("setToast(") && addCameraShot.includes("startFrame") && readFileSync(new URL("../src/shell/AddSceneEntries.jsx", import.meta.url), "utf8").includes("onClick={() => { addCameraShot(shell); onDone?.(); }}") && viewportToolbar.includes("<AddSceneEntries onDone={menu.close} />"));

// Dragging the one side column wide keeps MIN_STAGE_WIDTH beside it.
for (const windowWidth of [1100, 1440]) {
	const side = clampSidePanelWidth({ proposed: 999, windowWidth, gap: 3 });
	expect(`the side column at ${windowWidth}px keeps at least ${MIN_STAGE_WIDTH}px stage`, windowWidth - side - 12 >= MIN_STAGE_WIDTH);
}
expect("the side column never gets narrower than 180px", clampSidePanelWidth({ proposed: 10, windowWidth: 1440, gap: 3 }) === 180);

const shellCss = shellSource("../src/shell/shell.css");
const narrowCss = shellSource("../src/shell/narrow.css");
expect("shell.css reserves minimum stage width and sizes shot card off the dock width", shellCss.includes("--shell-stage-min:") && shellCss.includes("calc((100vw - var(--shell-gap) - var(--shell-center-right)) * .36)"));
expect("narrow.css keeps the tool rail reachable without hiding its scrollbar", narrowCss.includes("[data-narrow-panel] .vp-overlay-rail") && narrowCss.includes("scrollbar-width: thin") && !narrowCss.includes("scrollbar-width: none"));

if (failures) process.exit(1);
console.log("all resizable workspace checks PASS");
