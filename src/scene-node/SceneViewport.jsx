import { useEffect, useLayoutEffect, useMemo, useRef } from "react";
import { createSketchColors } from "./sketch.js";
import { createShotSurround } from "./shot-surround.js";
import ViewportToolbar from "../shell/ViewportToolbar.jsx";
import ReviewOverlay from "../review-overlay.jsx";
import ObjectGizmo from "../object-gizmo.jsx";
import { GIZMO_LAYER, PLAN_LAYER, DualRender } from "../dualview.jsx";
import { isEffectivelyHidden } from "../scene-objects.js";
import { ko } from "../locale.js";
import { Canvas, useThree } from "@react-three/fiber";
import { ContextLossGuard, GlRecoveryNotice } from "../gl-context-recovery.jsx";
import { RenderLoopController } from "../render-loop-controller.jsx";
import { ViewportLayoutInvalidator } from "../viewport-layout-invalidator.jsx";
import { KeyLightPuck, ObjectPathHandles } from "../stage-editor-gizmos.jsx";
import { CaptureRig } from "../stage-capture.jsx";
import { StageAtmosphere, StageLights, Room } from "../room.jsx";
import { GridFloor, PlanGrid } from "../grid-floor.jsx";
import { SetProps } from "../props.jsx";
import { ViewportPanes } from "../shell/ViewportPanes.jsx";
import { StagePlan } from "../shell/StagePlan.jsx";
import { RailControls } from "../shell/RailControls.jsx";
import { SceneCameras } from "./SceneCameras.jsx";
import { SceneCast } from "./SceneCast.jsx";
import Pencil3D from "./Pencil3D.jsx";
import Ruler3D from "./Ruler3D.jsx";
import { viewportTools } from "../viewport-tools.js";

function SketchFinish({ settings, source }) {
	const readStage = useThree(state => state.get);
	const colors = useMemo(() => createSketchColors(), []);
	useLayoutEffect(() => colors.dispose, [colors, source]);
	useLayoutEffect(() => {
		const { scene, invalidate } = readStage();
		scene.userData.finishLook = { sketch: colors, paint: settings.paint, occlusion: false, saturation: 1,
			line: { width: settings.width, amount: 1, own: 1, crease: .88 } };
		invalidate();
		return () => { delete scene.userData.finishLook; invalidate(); };
	}, [readStage, colors, settings]);
	return null;
}

export default function SceneViewport({ view }) {
	const surroundRef = useRef(null), studio = !view.lighting.sky && !(view.lighting.hdr && view.lighting.hdrBackground);
	const shotSurround = useMemo(() => ({ ref: surroundRef, draw: createShotSurround() }), []);
	const { viewportDrop, stageRef, renderActive, glRecovery, insetPos, workspaceLayout, source, propFrameRef,
		lighting, keyLight, uiTheme, gridView, keyLightSelected, preview, lookThroughShot, mainPaneRef, editorCamRef,
		selectHierarchy, changeKeyLight, endGestureUndo, floor, stageSceneObjects, sceneObjects, selectedSceneObjectId,
		tlFrameCount, tlFps, objectTracks, attachFrameRef, attachFrameAtRef, characters, propSyncRef, propWorldRef,
		workflowMode, poseObjectOpacity, cameraGizmoObject, lightGizmoObject, selectedSceneObject, gizmoSceneObject,
		gizmoMode, snapEnabled, posing, ikMode, playMode, shotCamRef, shotOutput, changeShotCameraFromGizmo,
		changeKeyLightFromGizmo, changeSceneObject, beginSceneTransaction, endSceneTransaction, charKeyToHierarchyId,
		routeOwner, pathPointIndex, setPathPointIndex, pathDragTokenRef, captureRef, insetPaneRef, shotPreviewRef,
		planCamRef, activeShot, webGlAvailable } = view;
	// A page out of sight gets no ResizeObserver call, and the canvas starts only once it has a size: have it measured.
	useEffect(() => { if (document.hidden) window.dispatchEvent(new Event("resize")); }, [glRecovery.epoch]);
	return (
		<div className="viewport" data-drop={viewportDrop.over ? "over" : undefined} {...viewportDrop.handlers}>
		<ViewportToolbar />
		<ReviewOverlay />
			<div className="stage" id="stage" ref={stageRef} data-render-loop="demand" data-render-activity={renderActive ? "active" : "idle"}>
				<Canvas
					shadows="percentage"
					frameloop="demand"
					dpr={[1, 2]}
					resize={{ offsetSize: true }}
					gl={{ preserveDrawingBuffer: true, antialias: true }}

					key={glRecovery.epoch}
				>
					<ContextLossGuard recovery={glRecovery} />
					{view.sketch.enabled && <SketchFinish settings={view.sketch} source={source} />}
					<RenderLoopController stageRef={stageRef} active={renderActive} />
					<ViewportLayoutInvalidator
						insetX={insetPos?.x ?? null}
						insetY={insetPos?.y ?? null}
						insetWidth={workspaceLayout.insetWidth}
						insetHeight={workspaceLayout.insetHeight}
						hierarchyWidth={workspaceLayout.hierarchyWidth}
						sidebarWidth={workspaceLayout.sidebarWidth}
						timelineHeight={workspaceLayout.timelineHeight}
						planZoom={workspaceLayout.planZoom}
					/>
					{source ? <source.Stage source={source} frameRef={propFrameRef} /> : <StageAtmosphere lighting={lighting} keyLight={keyLight} theme={uiTheme} grid={gridView} />}
					{!source && <StageLights keyLight={keyLight} lighting={lighting} neutral={gridView} light={uiTheme === "light"} />}
					<KeyLightPuck
						keyLight={keyLight}
						selected={keyLightSelected}
						visible={!source && !preview && !lookThroughShot}
						paneRef={mainPaneRef}
						camRef={editorCamRef}
						onSelect={() => selectHierarchy("light")}

						onChange={(patch) => changeKeyLight("puck", patch)}
						onDragEnd={endGestureUndo}
					/>
					{gridView && <PlanGrid layer={PLAN_LAYER} />}
					{gridView ? <GridFloor layer={GIZMO_LAYER} light={uiTheme === "light" && studio} /> : floor && <Room studio={studio} light={uiTheme === "light" && studio} />}
					<SetProps
						source={source} objects={stageSceneObjects}
						authoredObjects={sceneObjects}
						selectedId={ikMode ? null : selectedSceneObjectId}
						frameRef={propFrameRef}
						take={{ frameCount: tlFrameCount, fps: tlFps, objectTracks }}
						attachFrameRef={attachFrameRef}
						attachFrameAtRef={attachFrameAtRef}
						cast={characters}
						syncRef={propSyncRef} worldRef={propWorldRef}
						fadeOpacity={workflowMode === "pose" ? poseObjectOpacity : null}
					/>
					<SceneCameras view={view} />
					<SceneCast view={view} />
					<Pencil3D camRef={lookThroughShot ? shotCamRef : editorCamRef} paneRef={mainPaneRef} shotAspect={lookThroughShot ? shotOutput.aspect : null}
						strokes={view.pencil} run={view.runStudioAction} />
					<Ruler3D camRef={lookThroughShot ? shotCamRef : editorCamRef} paneRef={mainPaneRef} shotAspect={lookThroughShot ? shotOutput.aspect : null} />
					<StagePlan {...view} />
					<ObjectGizmo
						object={cameraGizmoObject ?? lightGizmoObject ?? (selectedSceneObject && !isEffectivelyHidden(selectedSceneObject, sceneObjects, characters) ? gizmoSceneObject : null)}
						objects={sceneObjects} boxOf={source?.instances.boxOf}
						mode={lightGizmoObject ? "move" : cameraGizmoObject ? (gizmoMode === "scale" ? "move" : gizmoMode) : gizmoMode}
						snap={snapEnabled}
						enabled={!posing && !ikMode && !playMode}
						paneRef={mainPaneRef}
						camRef={lookThroughShot ? shotCamRef : editorCamRef}
						shotAspect={lookThroughShot ? shotOutput.aspect : null}
						claimPointer={() => view.railDraw || view.pathDraw || viewportTools().measure}
						onChange={(id, patch, token) => (id === "__shotcam__" ? changeShotCameraFromGizmo(id, patch) : id === "__keylight__" ? changeKeyLightFromGizmo(id, patch) : changeSceneObject(id, patch, token))}
						onDragStart={(...args) => (cameraGizmoObject || lightGizmoObject ? undefined : beginSceneTransaction(...args))}
						onDragEnd={(...args) => {
							if (lightGizmoObject) endGestureUndo();
							else if (!cameraGizmoObject) endSceneTransaction(...args);
						}}
						onSelect={(id) =>
							selectHierarchy(
								id === "__shotcam__" ? "camera" : id === "__keylight__" ? "light" : id?.startsWith("char:") ? charKeyToHierarchyId(id) : id ? `object:${id}` : "props",
							)
						}
					/>
					<ObjectPathHandles
						path={routeOwner?.path ?? null}
						selectedIndex={pathPointIndex}
						mode={gizmoMode}
						enabled={!preview && !lookThroughShot && !ikMode && !posing && !!routeOwner?.path}
						paneRef={mainPaneRef}
						camRef={editorCamRef}
						onSelect={setPathPointIndex}
						onChangePath={(patch) => {
							if (!routeOwner) return;
							changeSceneObject(routeOwner.id, { path: patch === null ? null : { ...routeOwner.path, ...patch } }, pathDragTokenRef.current);
						}}
						onDragStart={() => {
							pathDragTokenRef.current = beginSceneTransaction({ owner: "object-path", cancel: () => {} });
						}}
						onDragEnd={() => {
							if (pathDragTokenRef.current) endSceneTransaction(pathDragTokenRef.current, { commit: true });
							pathDragTokenRef.current = null;
						}}
					/>
					<RailControls {...view} />
					<CaptureRig
						apiRef={captureRef}
						camRef={shotCamRef}
						width={shotOutput.width}
						height={shotOutput.height}
					/>
					<DualRender
						source={source}
						shotSurround={shotSurround}
						stageRef={stageRef}
						mainRef={mainPaneRef}
						insetRef={insetPaneRef}
						shotPreviewRef={shotPreviewRef}
						shotCamRef={shotCamRef}
						planCamRef={planCamRef}
						editorCamRef={editorCamRef}
						editorLook
						posing={ikMode}
						syncProps={() => view.propSyncRef.current?.()}
						playMode={preview}
						lookThrough={lookThroughShot}
						insetCollapsed={workspaceLayout.insetCollapsed}
						planZoom={workspaceLayout.planZoom}
						shotAspect={shotOutput.aspect}
						shotOptics={activeShot?.optics ?? null}
					/>
				</Canvas>
				{!webGlAvailable && (
					<div className="gl-lost-overlay" role="alert" data-testid="webgl-unavailable">
						<div className="gl-lost-card">
							<strong>{ko("3D graphics (WebGL) is turned off in this browser", "이 브라우저에서 3D 그래픽(WebGL)이 꺼져 있어요")}</strong>
							<p>{ko("Quit the browser completely (Cmd+Q) and reopen it, or turn on \"Use graphics acceleration when available\" in its settings. chrome://gpu shows the WebGL status.", "브라우저를 완전히 종료(Cmd+Q)했다가 다시 열거나, 설정에서 '가능한 경우 그래픽 가속 사용'을 켜세요. chrome://gpu 에서 WebGL 상태를 확인할 수 있어요.")}</p>
						</div>
					</div>
				)}

				<GlRecoveryNotice recovery={glRecovery} />
				{lookThroughShot && !ikMode && !preview && (
					<div className="scene-shot-surround" ref={surroundRef} aria-hidden="true"><div className="scene-shot-frame" /></div>
				)}
				<ViewportPanes {...view} />
			</div>
		</div>
	);
}
