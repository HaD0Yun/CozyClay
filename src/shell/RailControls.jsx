import { railViewAt } from "../camera-rail-head.js";
import { CameraRailScenePreview, CraneHandles } from "../stage-editor-gizmos.jsx";
import { CraneTurnRings } from "../crane-turn-rings.jsx";

export function RailControls(props) {
	const { preview, showRail, railCurve, activeCamera, craneSelectedIndex, gizmoMode, lookThroughShot, ikMode,
		posing, followTrack, activeShot, mainPaneRef, editorCamRef, shotsDomain, selectRailMark, railDraw } = props;
	return <>
		{!preview && showRail && (
			<CameraRailScenePreview
				points={railCurve.points}
				cumLen={railCurve.cumLen}
				length={railCurve.length}
				crane={activeCamera.craneHeight}
			/>
		)}
		{/* before CraneHandles: a press on a ring is the ring's, even over a dot */}
		<CraneTurnRings
			rail={railCurve}
			crane={activeCamera.craneHeight}
			selectedIndex={craneSelectedIndex}
			enabled={gizmoMode === "rotate" && !railDraw && !preview && !lookThroughShot && !ikMode && !posing && showRail && !!activeCamera.craneHeight}
			view={railCurve && craneSelectedIndex != null ? railViewAt(followTrack, activeShot, railCurve, activeCamera.craneHeight?.points?.[craneSelectedIndex]?.t) : null}
			paneRef={mainPaneRef}
			camRef={editorCamRef}
			onChangePoints={shotsDomain.changeCranePoints}
		/>
		<CraneHandles
			rail={railCurve}
			crane={activeCamera.craneHeight}
			controlPoints={activeCamera.cameraRail}
			selectedIndex={craneSelectedIndex}
			mode={gizmoMode}
			enabled={!railDraw && !preview && !lookThroughShot && !ikMode && !posing && showRail && !!activeCamera.craneHeight}
			paneRef={mainPaneRef}
			camRef={editorCamRef}
			onSelect={selectRailMark}
			onChangePoints={shotsDomain.changeCranePoints}
			onChangeRail={shotsDomain.changeCraneRail}
		/>
	</>;
}
