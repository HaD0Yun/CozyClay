import ObjectGizmo from "../object-gizmo.jsx";
import { NEW_CHARACTER_MODEL as TRACK_RIG } from "../scenes.js";
import { LowvisSkin } from "../lowvis/studio/skin.jsx";
import { ObjectCarrier } from "../props.jsx";
import { PlaybackCharacter } from "../stage-characters.jsx";
import { PoseKeyGhosts } from "../pose-key-ghosts.jsx";
import { IkHandles } from "../posestudio.jsx";
import { FingerHandles } from "../finger-handles.jsx";

export function SceneCast({ view }) {
	const { characterViews, rigs, rigMountEpoch, sceneObjectLookupRef, propFrameRef, tlFrameCount, tlFps, objectTracks,
		carrierRegistryRef, shots, appContext, tlFrame, ikMode, lookThroughShot, gizmoView,
		playMode, posing, characterGizmoObject, gizmoMode, snapEnabled, mainPaneRef, shotCamRef, editorCamRef,
		shotOutput, moveGizmo, ikChains, ikFkJoints, ikState,
		ikFocus, focusIkHandle, ikSolve, ikDragEnd, fingerEditing, fingerExposureRef, handFingers } = view;
	return <>
		{characterViews.map((view) => view.model === TRACK_RIG && rigs[view.id] && <LowvisSkin key={`${view.id}:${rigMountEpoch}`} rig={rigs[view.id]} tint={view.tint} colour={view.colour} scale={view.scale} pickId={view.pickId} />)}
		<group>
		{characterViews.map((view) => (
			// Always wrapped, grouped or not: giving or taking a parent
			// must not remount the rig the playback effects hold.
			<ObjectCarrier
				key={`${view.id}:${rigMountEpoch}`}
				objectId={view.parent}
				objectsRef={sceneObjectLookupRef}
				frameRef={propFrameRef}
				take={{ frameCount: tlFrameCount, fps: tlFps, objectTracks }}
				registryRef={carrierRegistryRef}
			>
				<PlaybackCharacter
					entry={view.entry}
					shots={shots}
					model={view.model}
					tint={view.tint}
					partColoursEnabled={view.partColoursEnabled}
					partColoursMode={view.partColoursMode}
					pose={view.pose}
					scale={view.scale}
					onRig={view.onRig} pickId={view.pickId}
				/>
			</ObjectCarrier>
		))}
		</group>
		<PoseKeyGhosts app={appContext} rig={view.poseRig} characterId={view.poseSubject.id} frame={tlFrame} on={ikMode} hidden={lookThroughShot} />
		{gizmoView && !playMode && !posing && !ikMode && (
			<ObjectGizmo
				pickOnly
				object={characterGizmoObject}
				objects={characterGizmoObject ? [characterGizmoObject] : []}
				mode={gizmoMode}
				snap={snapEnabled}
				enabled={!posing && !ikMode && !playMode && !!characterGizmoObject}
				paneRef={mainPaneRef}
				camRef={lookThroughShot ? shotCamRef : editorCamRef}
				shotAspect={lookThroughShot ? shotOutput.aspect : null}
				onChange={moveGizmo}
			/>
		)}
		<IkHandles
			chains={ikChains} size={view.poseSize}
			fkJoints={ikFkJoints}
			ikState={ikState}
			enabled={ikMode && !posing && !playMode}
			focus={ikFocus}
			onFocus={focusIkHandle}
			onSolve={ikSolve}
			onDragEnd={ikDragEnd}
			focusToolsHidden={fingerEditing} exposureProbeRef={fingerExposureRef}
		/>
		<FingerHandles fingers={handFingers} enabled={fingerEditing && ikMode && !posing && !playMode}
			onSolve={ikSolve} onDragEnd={ikDragEnd} exposureProbeRef={fingerExposureRef} />
	</>;
}
