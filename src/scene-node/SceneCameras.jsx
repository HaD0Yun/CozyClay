import { shotAtFrame } from "../cuts.js";
import { updateShotMetrics } from "../stage-gizmo.js";
import { objectSize } from "../scene-objects.js";
import { PerspectiveCamera, OrthographicCamera } from "@react-three/drei";
import { ShotRig, MoveRig, FollowCamRig, EditorCamSeed, CameraGlide, ShotLookApplier } from "../stage-canvas-rigs.jsx";
import { ShotCameraGhost } from "../stage-editor-gizmos.jsx";
import { RailRecordingRig } from "../use-rail-recording.jsx";
import { FlyControls } from "../controls.jsx";
import { SourceCamera } from "./SourceCamera.jsx";
export function SceneCameras({ view }) {
	const { shotCamRef, ikMode, lookThroughShot, fovDeg, WORLD, editorCamRef, poserCamRef, planCamRef, preset,
		nonce, shotPresetAppliedRef, shotCameraPosRef, framingSubject, cameraSubjectsAt, shots, propFrameRef,
		look, tlPlaying, setCameraPos, setSubjectVisible, subjectVisibleRef, movePlaying, followCamActive,
		hasCameraKeys, preview, posing, tlFrame, tlFps, cameraKeys, playbackScene, flyingRef, manualCameraOverrideRef,
		finishCameraMove, railRecording, activeShot, playMode, poserLook, editorLook, selectedSceneObject,
		commitManualCameraFraming, flySpeed, setFlySpeed, source, activeChar, mainPaneRef, camGlide, setCamGlide,
		shotOutput, shotCameraSelected, setFovDeg } = view;
	return <>
		<PerspectiveCamera
			ref={shotCamRef}
			makeDefault={!ikMode && lookThroughShot}
			fov={fovDeg}
			near={0.1}
			far={WORLD.cameraFar}
			position={[0.97, 1.62, 2.39]}
		/>
		{/* the EDITOR camera: the user's working eye. Fixed lens — the
		    shot's focal length belongs to the recording, not to the
		    operator's own view of the set. */}
		<PerspectiveCamera
			ref={editorCamRef}
			makeDefault={!ikMode && !lookThroughShot}
			fov={55}
			near={0.1}
			far={WORLD.cameraFar}
			position={[3.6, 2.7, 5.4]}
		/>
		{/* the poser camera is the default (event/raycast) camera in
		    IK mode so handle hit-testing matches what you see */}
		<PerspectiveCamera
			ref={poserCamRef}
			makeDefault={ikMode}
			fov={fovDeg}
			near={0.1}
			far={WORLD.cameraFar}
			position={[0.97, 1.62, 2.39]}
		/>
		{/* a plan is a plan: orthographic, framed to the working area, so
		    pucks stay the same size wherever they sit */}
		<OrthographicCamera
			ref={planCamRef}
			near={0.1}
			far={80}
			position={[0, 24, 0]}
			rotation={[-Math.PI / 2, 0, 0]}
		/>
		<ShotRig
			preset={preset}
			nonce={nonce}
			appliedPresetRef={shotPresetAppliedRef}
			lastPosRef={shotCameraPosRef}
			fovDeg={fovDeg}
			subject={framingSubject}
			subjectsAt={(frame) => cameraSubjectsAt(shotAtFrame(shots, frame), frame)} frameRef={propFrameRef}
			camRef={shotCamRef}
			look={look}
			onFramed={commitManualCameraFraming}
			onMetrics={(p, visible) => updateShotMetrics({ position: p, visible, playing: tlPlaying, setCameraPos, setSubjectVisible, cameraRef: shotCameraPosRef, visibleRef: subjectVisibleRef })}
		/>
		<MoveRig
			playing={movePlaying}
			following={!followCamActive && hasCameraKeys && (preview || (!ikMode && !posing))}
			followFrame={tlFrame}
			frameRef={propFrameRef}
			fps={tlFps}
			keys={cameraKeys}
			shots={shots}
			scene={playbackScene}
			camRef={shotCamRef}
			look={look}
			isInterrupted={() => (lookThroughShot && flyingRef.current) || manualCameraOverrideRef.current}
			onDone={finishCameraMove}
		/>
		<SourceCamera
			source={source}
			shots={shots}
			frameRef={propFrameRef}
			camRef={shotCamRef}
			look={look}
			setFovDeg={setFovDeg}
			isInterrupted={() => (lookThroughShot && flyingRef.current) || manualCameraOverrideRef.current}
		/>
		<FollowCamRig
			enabled={followCamActive && !movePlaying && !railRecording.active}
			frame={tlFrame}
			frameRef={propFrameRef}
			scene={playbackScene}
			shot={activeShot}
			camRef={shotCamRef}
			look={look}
			isInterrupted={() => (lookThroughShot && flyingRef.current) || manualCameraOverrideRef.current}
		/>
		<RailRecordingRig recording={railRecording} />
		<FlyControls
			enabled={!posing && !playMode && !railRecording.active}
			camRef={ikMode ? poserCamRef : lookThroughShot ? shotCamRef : editorCamRef}
			look={ikMode ? poserLook : lookThroughShot ? look : editorLook}
			getPivot={() => {
				if (!selectedSceneObject) return null;
				const size = objectSize(selectedSceneObject);
				return { x: selectedSceneObject.x, y: (selectedSceneObject.y ?? 0) + size.height / 2, z: selectedSceneObject.z };
			}}
		onFlyStateChange={(flying) => {
			flyingRef.current = flying;
		}}
			onCameraChange={lookThroughShot && !ikMode ? commitManualCameraFraming : undefined}
			speed={flySpeed}
			onSpeedChange={setFlySpeed}
		/>
		<EditorCamSeed key={source?.sceneId} camRef={editorCamRef} lookRef={editorLook} subject={activeChar} seed={view.editorSeed} resume={view.editorResume} paneRef={mainPaneRef} />
		<CameraGlide glide={camGlide} camRef={editorCamRef} lookRef={editorLook} onDone={() => { setCamGlide(null); window.dispatchEvent(new Event("cozyclay:editor-framed")); }} />
		<ShotLookApplier camRef={shotCamRef} look={look} />
		<ShotCameraGhost
			camRef={shotCamRef}
			fovDeg={fovDeg}
			aspect={shotOutput.aspect}
			visible={!preview && !lookThroughShot && !ikMode && !posing}
			selected={shotCameraSelected}
		/>
	</>;
}
