import { insertPathMark, strokeToPathPoints, pathMetrics, createObjectPath } from "../object-path.js";
import { ko } from "../locale.js";
import { simplifyStroke } from "../camera-follow.js";
import { PlanBoard } from "../planview.jsx";
import { useThree } from "@react-three/fiber";
import FloorStroke3D from "../scene-node/FloorStroke3D.jsx";
import { surfacePointIn } from "../scene-node/surface-pick.js";

export function StagePlan(props) {
	const { planHostRef, planCamRef, workspaceLayout, setPlanZoom, railDraw, pathDraw,
		cameraSubjects, shotCamRef, look, fovDeg, characters, characterViews, moveCharacter, beginCameraFramingGesture,
		activeChar, waypoints,
		settleObjects, setSelectedHierarchyId, charKeyToHierarchyId, stageSceneObjects, selectedSceneObjectId,
		changeSceneObject, beginSceneTransaction, endSceneTransaction, railCurve, routeOwner, pathPointIndex,
		setPathPointIndex, planPathTokenRef, setToast, motion, subjectTrack, keyLight, shotsDomain, pathTarget,
		setPathDraw, commitManualCameraFraming, activeShot, lookThroughShot, editorCamRef, mainPaneRef, shotOutput } = props;
	const scene = useThree((state) => state.scene);
	const drawRail = (stroke) => {
		// Nobody to follow: the rail holds what the shot had in the middle of its picture.
		const alone = !cameraSubjects.at(activeShot, activeShot.startFrame).length;
		const [x, y, z] = alone ? surfacePointIn(scene, shotCamRef.current, { x: 0, y: 0 }) : [];
		shotsDomain.drawCameraRail(stroke, alone ? { point: { x, y, z } } : null);
	};
	const pathHeight = pathTarget && !pathTarget.attach ? pathTarget.y ?? 0 : 0;
	const drawPath = (stroke) => {
		if (!pathTarget) return;
		// The stroke keeps its shape, as the camera rail's does; the
		// operator adds the dots they want to hold by double-clicking
		// the line. The route starts at the height
		// the object stands at, so a raised body (a chassis on its
		// wheels, a prop on a table) travels where it is instead of
		// dropping to the floor; changing height comes later, from
		// dragging a point in the scene.
		const points = strokeToPathPoints(stroke, simplifyStroke).map((point) => ({ ...point, y: pathHeight }));
		if (points.length < 2) return;
		const token = beginSceneTransaction({ owner: "object-path", cancel: () => {} });
		// A new stroke is a new shape: marks belong to the old one.
		changeSceneObject(pathTarget.id, { path: { ...(pathTarget.path ?? {}), points, marks: [] } }, token);
		endSceneTransaction(token, { commit: true });
		setPathPointIndex(null);
		setPathDraw(false);
		const metrics = pathMetrics(createObjectPath({ points }));
		setToast(ko(`Travel path drawn — ${metrics.length.toFixed(1)} m, ${points.length} points`,
			`이동 경로를 그렸어요 — ${metrics.length.toFixed(1)} m, 점 ${points.length}개`,
			`已绘制移动路径 — ${metrics.length.toFixed(1)} 米，${points.length} 个点`));
	};
	return (<>
		<FloorStroke3D armed={railDraw || pathDraw} camRef={lookThroughShot ? shotCamRef : editorCamRef} paneRef={mainPaneRef}
			shotAspect={lookThroughShot ? shotOutput.aspect : null} height={railDraw ? 0 : pathHeight} onStroke={railDraw ? drawRail : drawPath} />
		<PlanBoard
			hostRef={planHostRef}
			planCamRef={planCamRef}
			planZoom={workspaceLayout.planZoom} onPlanZoom={setPlanZoom} planOpen={!workspaceLayout.insetCollapsed || railDraw || pathDraw} cast={cameraSubjects.cast}
			shotCamRef={shotCamRef}
			look={look}
			fovDeg={fovDeg}
			characters={characters}
			characterPlacements={characterViews}
			onMoveCharacter={moveCharacter}
			onCameraGestureStart={beginCameraFramingGesture}
			pathStart={activeChar}
			waypoints={waypoints}
			// Selection switch first, then the producer begins its
			// transaction (plan §6.4): the settle here commits any
			// previously open drag as one entry so the fresh token
			// issued by onObjectMoveStart cannot leak.
			onSelectEntity={(id) => {
				settleObjects?.();
				setSelectedHierarchyId(id.startsWith("object:") ? id : id === "cam" ? "camera" : charKeyToHierarchyId(id));
			}}
			sceneObjects={stageSceneObjects}
			selectedSceneObjectId={selectedSceneObjectId}
			onMoveSceneObject={changeSceneObject}
			onObjectMoveStart={beginSceneTransaction}
			onObjectMoveEnd={endSceneTransaction}
			cameraRailPoints={railCurve ? railCurve.points : null}
			railDraw={railDraw}
			pathDraw={pathDraw}
			objectPath={routeOwner?.path ?? null}
			objectPathSelectedIndex={pathPointIndex}
			onObjectPathPointSelect={setPathPointIndex}
			onObjectPathChange={(patch) => {
				const path = routeOwner?.path;
				if (!path) return;
				// Inside the gesture's own transaction (planPathTokenRef), like
				// the 3D view. The board bends the floor route only; a point's
				// height is the scene's business, so y rides through untouched.
				changeSceneObject(routeOwner.id, { path: { ...path, ...patch } }, planPathTokenRef.current);
			}}
			onObjectPathMarkInsert={(t) => {
				const path = routeOwner?.path;
				if (!path) return;
				// The new dot is born with the lean the route already has there,
				// and it goes to the record that owns the route (the selected
				// group may only contain it).
				const added = insertPathMark(path, t);
				if (!added) return;
				const token = beginSceneTransaction({ owner: "object-path", cancel: () => {} });
				changeSceneObject(routeOwner.id, { path: { ...path, marks: added.marks } }, token);
				endSceneTransaction(token, { commit: true });
				setPathPointIndex(added.index);
				setToast(ko("Dot added — drag it to bend the route", "점을 추가했어요 — 끌어서 경로를 휘세요"));
			}}
			onObjectPathGestureStart={() => {
				planPathTokenRef.current = beginSceneTransaction({ owner: "object-path", cancel: () => { planPathTokenRef.current = null; } });
			}}
			onObjectPathGestureEnd={(commit) => {
				if (planPathTokenRef.current != null) endSceneTransaction(planPathTokenRef.current, { commit });
				planPathTokenRef.current = null;
			}}
			subjectTrack={motion ? subjectTrack : null}
			keyLight={keyLight}
			onRailStroke={drawRail}
			onPathStroke={drawPath}
			onCameraChange={commitManualCameraFraming}
		/>
	</>);
}
