import { useStudioPlaybackFrame, useStudioShell } from "./studio-shell-context.js";
import { ko } from "../locale.js";
import { detailsSelection } from "./details-selection.js";
import LightPanel from "../panels/LightPanel.jsx";
import CameraPanel from "../panels/CameraPanel.jsx";
import ReviewPanel from "../panels/ReviewPanel.jsx";
import SubjectsPanel from "../panels/SubjectsPanel.jsx";
import CharacterTransformPanel from "../panels/CharacterTransformPanel.jsx";
import RigPanel from "../panels/RigPanel.jsx";
import ProxyFigurePanel from "../panels/ProxyFigurePanel.jsx";
import PosePanel from "../panels/PosePanel.jsx";
import RigControlPanel from "../panels/RigControlPanel.jsx";
import EnvironmentPanel from "../panels/EnvironmentPanel.jsx";
import PropsPanel from "../panels/PropsPanel.jsx";
import ObjectTransformPanel from "../panels/ObjectTransformPanel.jsx";
import ObjectPathPanel from "../panels/ObjectPathPanel.jsx";
import ObjectLookPanel from "../panels/ObjectLookPanel.jsx";
import { posePanelControls } from "./pose-controls.js";
import "../panels/details.css";

export default function DetailsSlot() {
	const {
		selectedHierarchyId, sceneSaveError,
		selectedSceneObject, rigSelection,
		inspectorActionsOpen, setInspectorActionsOpen, runStudioAction, deleteSelectedSceneObject, inspectorHasContent,
		keyLightSelected, keyLight, lighting, source, isCameraSelection,
		shot: sceneShot, moveSequence, cameraKeys, activeShot, cameraReadoutAt,
		isCharacterSelection, characters, openStudio,
		posing, workflowMode, activeChar, activeCharIndex,
		selectablePoses, ikMode, ikApplyPoseAsKey, motion,
		appContext, activeRig,
		isRigSelection, ikChains, ikFocus, footSnap, poseObjectOpacity, setPoseObjectOpacity,
		ikEditTool, activeFigure,
		sceneObjects,
		hasEnvSheet, environment, style, environmentImage,
		inspectorDrop, cutoutInputRef, meshInputRef, importCutout,
		importMesh, selectHierarchy, snapEnabled, setSnapEnabled,
		attachTargetLabel, beginSceneTransaction, endSceneTransaction,
		matteCanvasRef, matteStats, matteMode, setMatteMode, matteEditorRef,
		matteTolerance, setMatteTolerance, matteBrush, setMatteBrush, matteShrink,
		setMatteShrink, matteFeather, setMatteFeather, matteBusy,
		autoColor, recentObjectColors, rememberSceneObjectColor, objectColorDraft, setObjectColorDraft,
	} = useStudioShell(), shot = cameraReadoutAt(useStudioPlaybackFrame()).shot ?? sceneShot;
	const selection = detailsSelection({ selectedHierarchyId, selectedSceneObject, rigSelection, characters, shot, inspectorHasContent });
	const { resetPose, fingerPanel } = posePanelControls(useStudioShell());
	return (
		<aside className="panel hierarchy-sidebar inspector-sidebar" data-inspector={selectedHierarchyId}>
			{/* Save failures live above the tab content, not inside the Props
			    card: that card is hidden whenever any hierarchy node is
			    selected, and saves fire exactly while objects are being
			    edited — the one case where a failure line inside it is
			    invisible. As a sibling of the tab panes this line stays
			    on screen for every selection and every tab until the
			    next successful write clears it (plan §8.4); the one-shot
			    toast still announces each failure episode. */}
			{sceneSaveError && (
				<p className="scene-save-error" role="status">
					{sceneSaveError}
				</p>
			)}
			<section className="inspector-pane">
			<div className="inspector-heading details-panel-head">
				{/* #570: the selection is the panel's title; "Details" only
				    names an empty panel. */}
				{selection ? (
					<div className="details-selection" data-testid="details-selection" title={selection.type}>
						<span className="details-selection-name inspector-heading-selection">{selection.name}</span>
					</div>
				) : <strong className="details-panel-title">{ko("Details", "세부 정보")}</strong>}
				{selectedSceneObject && (
					<div className="inspector-actions-wrap">
						<button
							type="button"
							className="inspector-actions-trigger"
							aria-label={ko("Object actions", "오브젝트 작업")}
							aria-expanded={inspectorActionsOpen}
							onClick={() => setInspectorActionsOpen((open) => !open)}
						>
							⋮
						</button>
						{inspectorActionsOpen && (
							<div className="inspector-actions-menu" role="menu">
								<button type="button" role="menuitem" onClick={() => { runStudioAction("object.duplicate"); setInspectorActionsOpen(false); }}>
									{ko("Duplicate", "복제")}
								</button>
								<button type="button" role="menuitem" onClick={() => { deleteSelectedSceneObject(); setInspectorActionsOpen(false); }}>
									{ko("Delete", "삭제")}
								</button>
							</div>
						)}
					</div>
				)}
			</div>
			<div className="inspector-scroll">
		{/* Nothing is selected that owns settings — say so rather than
		    showing an empty column the user has to interpret. */}
		{!inspectorHasContent && (
			<p className="inspector-empty" data-inspector-empty role="status">
				{ko(
					"Select the camera, a character, the light, the environment or a prop in the Outliner, and its settings appear here.",
					"아웃라이너에서 카메라, 인물, 조명, 환경, 소품을 고르면 그 설정이 여기 나타납니다.",
				)}
			</p>
		)}
		{/* Shot TYPE presets live in the viewport toolbar dropdown — not
			    duplicated here. */}

			{/* Camera animation is authored against the same playhead as motion,
			    so keep its controls beside the Motion tools as well as Shot setup. */}
			<LightPanel keyLightSelected={keyLightSelected} keyLight={keyLight} lighting={lighting} sceneLit={Boolean(source)} />
			{/* Lens, Recenter and Record used to live here as well as in the
			    viewport camera bar and the topbar Export menu. One home each
			    (#193, R1): framing is the bar's job, delivery is Export's, and
			    selecting the camera now switches to Camera mode so the bar's
			    controls are on screen when this panel opens. */}
			<CameraPanel isCameraSelection={isCameraSelection} shot={shot} moveSequence={moveSequence} cameraKeys={cameraKeys} activeShot={activeShot} />
			<ReviewPanel hidden={!isCameraSelection} />

		<SubjectsPanel
			isCharacterSelection={isCharacterSelection}
			characters={characters}
			openStudio={openStudio}
			posing={posing}
		/>

		{/* Scene mode: the viewport gizmo and Move/Rotate/Scale are the primary
		    path, so the numeric form starts folded (R5). Motion mode hides
		    those tools, so the same foldout becomes the open Placement row —
		    where the body stands on stage, which is all Motion can restage.
		    Foldout reads defaultOpen once, so the key remounts it per mode. */}
		<CharacterTransformPanel
			workflowMode={workflowMode}
			isCharacterSelection={isCharacterSelection}
			activeChar={activeChar}
		/>

		{/* Rig and Pose are chosen once when a character is cast and then left
		    alone, so they open on demand — Subject and Prompt are the panels
		    you actually work in. */}
		<RigPanel
			isCharacterSelection={isCharacterSelection}
			activeChar={activeChar}
		/>

		<ProxyFigurePanel
			isCharacterSelection={isCharacterSelection}
			activeChar={activeChar}
		/>

		<PosePanel
			isCharacterSelection={isCharacterSelection}
			activeCharIndex={activeCharIndex}
			selectablePoses={selectablePoses}
			activeChar={activeChar}
			ikMode={ikMode}
			ikApplyPoseAsKey={ikApplyPoseAsKey}
			motion={motion}
			setToast={appContext.notify}
			activeRig={activeRig}
		/>


			<RigControlPanel
				isRigSelection={isRigSelection || (ikMode && !!activeFigure)} figure={activeFigure}
				rigSelection={rigSelection}
				ikChains={ikChains}
				ikFocus={ikFocus}
				footSnap={footSnap}
				poseObjectOpacity={poseObjectOpacity}
				setPoseObjectOpacity={setPoseObjectOpacity}
				ikMode={ikMode}
				motion={motion}
				ikEditTool={ikEditTool}
				onResetPose={() => resetPose(activeFigure?.id ?? activeChar.id)}
				fingerPanel={fingerPanel}
			/>

		<EnvironmentPanel
			selectedHierarchyId={selectedHierarchyId}
			hasEnvSheet={hasEnvSheet}
			environment={environment}
			style={style}
			environmentImage={environmentImage}
			setToast={appContext.notify}
		/>

		<PropsPanel
			selectedHierarchyId={selectedHierarchyId}
			inspectorDrop={inspectorDrop}
			cutoutInputRef={cutoutInputRef}
			meshInputRef={meshInputRef}
			importCutout={importCutout}
			importMesh={importMesh}
			sceneObjects={sceneObjects}
			selectHierarchy={selectHierarchy}
		/>

		<ObjectTransformPanel
			selectedSceneObject={selectedSceneObject}
			snapEnabled={snapEnabled}
			setSnapEnabled={setSnapEnabled}
			attachTargetLabel={attachTargetLabel}
			sceneObjects={sceneObjects}
			beginSceneTransaction={beginSceneTransaction}
			endSceneTransaction={endSceneTransaction}
			matteCanvasRef={matteCanvasRef}
			matteStats={matteStats}
			matteMode={matteMode}
			setMatteMode={setMatteMode}
			matteEditorRef={matteEditorRef}
			matteTolerance={matteTolerance}
			setMatteTolerance={setMatteTolerance}
			matteBrush={matteBrush}
			setMatteBrush={setMatteBrush}
			matteShrink={matteShrink}
			setMatteShrink={setMatteShrink}
			matteFeather={matteFeather}
			setMatteFeather={setMatteFeather}
			matteBusy={matteBusy}
			autoColor={autoColor}
			recentObjectColors={recentObjectColors}
			rememberSceneObjectColor={rememberSceneObjectColor}
			objectColorDraft={objectColorDraft}
			setObjectColorDraft={setObjectColorDraft}
		/>
		<ObjectPathPanel />
		<ObjectLookPanel />
			</div>
			</section>
		</aside>
	);
}
