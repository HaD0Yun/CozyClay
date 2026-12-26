import * as THREE from "three";
import { useState, useRef, useMemo, useCallback } from "react";
import { DEFAULT_CAMERA_POSITION, PRESETS } from "../stage-startup-defaults.js";
import { moveSequenceSlateKo } from "../stage-labels-ko.js";
import { useShotSubjects, useShotCameraTracks } from "../use-shot-camera-tracks.js";
import { subjectsCenter } from "../shot-subjects.js";
import { shotAtFrame } from "../cuts.js";
import { useFollowedObjects } from "./followed-objects.js";
import { createFollowTargets } from "./follow-targets.js";
import { heldAim } from "./edit-shots.js";
import { deriveShot, SUBJECT_HEIGHT_M } from "../shot.js";
import { moveSequenceSlate, moveSequencePhrase, captureFraming } from "../camera-move.js";
import { classifyMoveSequence } from "../camera-key-moves.js";
import { carriedPointAt } from "../object-travel.js";
import { sampleAt } from "../sample-at.js";
import { buildRail } from "../camera-follow.js";
import { railViewAt, railHandTurn } from "../camera-rail-head.js";
import { playbackSceneWithTrack, followCameraActive } from "../stage-gizmo.js";
import { useCameraPerformance } from "../use-rail-recording.jsx";
import { ko } from "../locale.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { createCameraReadout } from "../camera-readout.js";
import { cameraRoll } from "../camera-block.js";
import { railCameraOwner, resolveRailSchedule, isRailUsable, RAIL_OWNER_KEYS } from "../camera-rail-schedule.js";
import { WORLD as DEFAULT_WORLD } from "../world-scale.js";
import { isEffectivelyHidden } from "../scene-objects.js";
import { boundFraming, presetFraming, shiftRailPatch } from "./camera-framing.js";

const CAMERA_PITCH_LIMIT = Math.PI / 2;

export function useCamera(view) {
	const { selectedHierarchyId, lookThroughShot, ikMode, look, shotCamRef, commitManualCameraFraming, characters,
		sceneObjects, shots, tlFrameCount, tlFps, activeChar, tlFrame, filmback, cameraKeys, activeShot,
		cameraRail, activeCamera, workflowMode, setCraneSelectedIndex, setTlFrame, tlPlaying, setTlPlaying,
		propFrameRef, stageRef, enterShotLook, manualCameraOverrideRef, setMovePlaying, cameraPreviewEndRef,
		runStudioAction, setToast, preview, posing, changeActiveCamera, source,
		selectedSceneObject, objectBound, sceneBounds } = view;
	const [cameraPos, setCameraPos] = useState(DEFAULT_CAMERA_POSITION);
	const [subjectVisible, setSubjectVisible] = useState(true);
	const [preset, setPreset] = useState("medium");
	const [fovDeg, setFovState] = useState(PRESETS.medium.fov);
	const uncutLensRef = useRef(false), lensOwnerRef = useRef(null);
	lensOwnerRef.current = { source, shots, setToast };
	// Where no shot covers the playhead, a lens pick is temporary until a shot is added.
	const setFovDeg = useCallback((next, reason) => {
		setFovState(next);
		const { source: liveSource, shots: liveShots, setToast: notify } = lensOwnerRef.current;
		if (reason === "source-reset") {
			if (!uncutLensRef.current) return;
			uncutLensRef.current = false;
			notify(ko("No shot covers this frame — lens returned to the scene camera. Add a shot to keep it.", "이 프레임에 샷이 없어 장면 카메라 렌즈로 돌아갔어요. 샷을 추가하면 렌즈가 유지됩니다.", "此帧没有镜头，焦距已恢复为场景摄影机。添加镜头即可保留。"));
		} else if (reason !== "source-init" && liveSource?.camera?.isPerspectiveCamera && !shotAtFrame(liveShots, playbackFrame())) {
			uncutLensRef.current = true;
			notify(ko("No shot at this frame — add a shot to keep this lens.", "이 프레임에 샷이 없어요 — 이 렌즈를 유지하려면 샷을 추가하세요.", "此帧没有镜头 — 添加镜头以保留此焦距。"));
		} else uncutLensRef.current = false;
	}, []);
	const subjectVisibleRef = useRef(true), shotSeededRef = useRef(false), shotCameraPosRef = useRef(null);
	const flyingRef = useRef(false);
	const motion = null;
	const shotCameraSelected = selectedHierarchyId === "camera";
	// Bumped when the gizmo turns the camera, so the proxy below shows the new angle.
	const [cameraLookTick, setCameraLookTick] = useState(0);
	const cameraGizmoObject = useMemo(() => {
		if (lookThroughShot || ikMode || !shotCameraSelected) return null;
		return {
			id: "__shotcam__", x: cameraPos.x, y: Math.max(0, cameraPos.y - 0.12), z: cameraPos.z,
			height: 0.24, footprint: { width: 0.34, depth: 0.34 },
			// The gizmo reads and writes the scene-object keys: rot (yaw), rotX (pitch).
			rot: THREE.MathUtils.radToDeg(look.current.yaw), rotX: THREE.MathUtils.radToDeg(look.current.pitch),
			rotZ: THREE.MathUtils.radToDeg(look.current.roll ?? 0), scaleX: 1, scaleY: 1, scaleZ: 1,
		};
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [cameraPos, cameraLookTick, lookThroughShot, ikMode, shotCameraSelected]);
	// The gizmo's proxy stands 0.12 m under the lens; the Details Transform writes the lens height itself.
	function changeShotCameraFromGizmo(_id, patch) { setShotCameraTransform(patch.y === undefined ? patch : { ...patch, y: patch.y + 0.12 }); }
	function setShotCameraTransform(patch) {
		const cam = shotCamRef.current;
		if (!cam) return;
		// as far as an object may stand, or as far as the scene's own camera already does
		const within = axis => { const reach = Math.max(DEFAULT_WORLD.position, Math.abs(cam.position[axis])); return THREE.MathUtils.clamp(patch[axis], -reach, reach); };
		if (patch.x !== undefined) cam.position.x = within("x");
		if (patch.y !== undefined) cam.position.y = Math.max(0.12, patch.y);
		if (patch.z !== undefined) cam.position.z = within("z");
		if (patch.rot !== undefined) look.current.yaw = THREE.MathUtils.degToRad(patch.rot);
		if (patch.rotX !== undefined) look.current.pitch = THREE.MathUtils.clamp(THREE.MathUtils.degToRad(patch.rotX), -CAMERA_PITCH_LIMIT, CAMERA_PITCH_LIMIT);
		if (patch.rotZ !== undefined) look.current.roll = THREE.MathUtils.degToRad(cameraRoll(patch.rotZ));
		if (patch.rot !== undefined || patch.rotX !== undefined || patch.rotZ !== undefined) setCameraLookTick((tick) => tick + 1);
		cam.rotation.order = "YXZ";
		cam.rotation.set(look.current.pitch, look.current.yaw, look.current.roll ?? 0);
		commitManualCameraFraming();
	}
	const castObjects = useFollowedObjects(sceneObjects, shots, source);
	const cameraSubjects = useShotSubjects({ characters, objects: castObjects, shots, frameCount: tlFrameCount, fps: tlFps, activeId: activeChar.id, motion });
	const cameraSubjectsAt = cameraSubjects.at;
	const framingSubject = useMemo(() => subjectsCenter(cameraSubjectsAt(shotAtFrame(shots, tlFrame), tlFrame)) ?? { x: 0, y: 0, z: 0, rot: 0 }, [cameraSubjectsAt, shots, tlFrame]);
	const shot = useMemo(
		() => deriveShot(cameraPos, framingSubject, (fovDeg * Math.PI) / 180, SUBJECT_HEIGHT_M, filmback),
		[cameraPos, framingSubject, fovDeg, filmback],
	);

	// The derived move sequence: what the keyframings geometrically prove
	// segment by segment, not what a dropdown claims. Present from two keys.
	const moveSequence = useMemo(() => {
		if (cameraKeys.length < 2) return null;
		const segs = classifyMoveSequence(cameraKeys, frame => subjectsCenter(cameraSubjectsAt(activeShot, frame)), { fps: tlFps, ...filmback });
		return {
			segs,
			slate: moveSequenceSlate(segs),
			displaySlate: moveSequenceSlateKo(segs),
			phrase: moveSequencePhrase(segs),
			fromShot: segs[0].from,
			spanS: Math.round(((cameraKeys[cameraKeys.length - 1].frame - cameraKeys[0].frame) / tlFps) * 10) / 10,
		};
	}, [cameraKeys, activeShot, cameraSubjectsAt, filmback, tlFps]);
	function captureCurrentFraming() {
		const cam = shotCamRef.current;
		const pos = cam ? cam.position : cameraPos;
		return captureFraming({ pos: { x: pos.x, y: pos.y, z: pos.z }, yaw: look.current.yaw, pitch: look.current.pitch, fovDeg: cam?.fov ?? fovDeg, rollDeg: ((look.current.roll ?? 0) * 180) / Math.PI });
	}
	const playbackSceneBase = useMemo(() => ({
		frameCount: tlFrameCount,
		fps: tlFps,
		subject: activeChar,
		motion,
		cameraAnchor: activeChar,
		fovDeg,
		filmback,
	}), [tlFrameCount, tlFps, activeChar, motion, fovDeg, filmback]);
	const subjectCarry = useMemo(() => {
		const objects = new Map(sceneObjects.map((object) => [object.id, object]));
		return activeChar.parent ? (point, frame) => { const at = carriedPointAt(objects, activeChar.parent, { ...point, y: activeChar.y ?? 0 }, frame, { frameCount: tlFrameCount, fps: tlFps }); return { x: at.x, z: at.z }; } : null;
	}, [activeChar.parent, activeChar.y, sceneObjects, tlFrameCount, tlFps]);
	// The active editing layer keeps its own played root. Camera anchors are
	// sampled separately from each shot's named cast, including inactive takes.
	const subjectTrack = useMemo(() => {
		if (!shots.some((shot) => shot.camera?.mode === "follow" || shot.camera?.mode === "rail")) return null;
		const frames = Math.max(tlFrameCount, 1);
		return Array.from({ length: frames }, (_, frame) => {
			const subject = sampleAt(playbackSceneBase, null, frame).subject;
			return subjectCarry ? subjectCarry(subject, frame) : subject;
		});
	}, [shots, playbackSceneBase, tlFrameCount, subjectCarry]);

	// The dense rail (spline through the drawn control points) — shared by
	// the follow controller and the Top-View display.
	const railCurve = useMemo(() => (cameraRail ? buildRail(cameraRail) : null), [cameraRail]);
	const showRail = !!railCurve && (!activeCamera.keyedRail || (shotCameraSelected && workflowMode === "camera" && !lookThroughShot));
	// A rail shot with an aim holds its cast (or a world point) instead of the subject.
	const cameraAnchorTrack = cameraSubjects.track;
	const followTrack = useShotCameraTracks({ shots, fps: tlFps, filmback, fovDeg, characters, objects: castObjects, frameCount: tlFrameCount, activeId: activeChar.id, motion, subjects: cameraSubjects });
	function selectRailMark(index, shotId = activeShot?.id) {
		setCraneSelectedIndex(index, shotId);
		const shot = shots.find(row => row.id === shotId);
		if (!shot?.camera?.keyedRail || index == null) return;
		const curve = shot === activeShot ? railCurve : buildRail(shot.camera.cameraRail);
		const mark = railViewAt(followTrack, shot, curve, shot.camera.craneHeight?.points[index]?.t);
		if (mark) setTlFrame(mark.frame);
	}

	const playbackScene = useMemo(() => playbackSceneWithTrack(playbackSceneBase, subjectTrack, followTrack, cameraAnchorTrack), [playbackSceneBase, subjectTrack, followTrack, cameraAnchorTrack]);
	// A rail shot's camera as this render shows it (its aim take left out), with the head its track was built with:
	// turning the camera by hand measures the new head against exactly this pair.
	const railCameraAt = (shotId, frame) => {
		const row = shots.find((entry) => entry.id === shotId);
		return row ? { camera: sampleAt(playbackScene, { ...row, camera: { ...row.camera, aimTake: null } }, frame).camera, head: row.camera?.head ?? null } : null;
	};
	const cameraPerformance = useCameraPerformance({
		shot: activeShot, scene: playbackScene, fps: tlFps, playing: tlPlaying, setPlaying: setTlPlaying,
		setFrame: setTlFrame, frameRef: propFrameRef, camRef: shotCamRef, look, stageRef,
		enterShotLook, manualRef: manualCameraOverrideRef, setMovePlaying, previewEndRef: cameraPreviewEndRef,
		writeTake: (shotId, aimTake) => runStudioAction("shot.setCamera", { shotId, patch: { aimTake } }),
		writeKeys: (shotId, keys) => runStudioAction("shot.recordKeys", { shotId, keys }), notify: setToast,
		onLockError: () => setToast(ko("Camera recording needs mouse capture. Allow it and try again.", "카메라 녹화에는 마우스 캡처가 필요합니다. 허용한 뒤 다시 시도하세요.", "摄影机录制需要捕获鼠标。请允许后重试。")),
	});
	const railRecording = cameraPerformance.rail;
	const followCamActive = followCameraActive(activeCamera.mode, followTrack, tlPlaying ? playbackFrame() : tlFrame, preview, posing);
	const cameraReadoutAt = createCameraReadout({ scene: playbackScene, shots, filmback,
		subjectAt: (row, frame) => subjectsCenter(cameraSubjectsAt(row, frame)), fallback: { shot, transform: null, camera: null } });
	// One undoable path for Shot presets, Cam presets and Recenter: moves the camera and writes the shot
	// (creating one when uncut) so preview, capture and export always agree.
	function commitFraming({ pos, yaw, pitch, roll = 0, fovDeg: nextFov, cameraPresetId }) {
		const cam = shotCamRef.current;
		if (!cam) return;
		const existing = shotAtFrame(shots, playbackFrame());
		cam.position.set(pos.x, pos.y, pos.z);
		Object.assign(look.current, { yaw, pitch, roll });
		cam.rotation.order = "YXZ"; cam.rotation.set(pitch, yaw, roll);
		if (Number.isFinite(nextFov)) { cam.fov = nextFov; cam.updateProjectionMatrix(); setFovState(nextFov); }
		setCameraLookTick(tick => tick + 1);
		const tx = runStudioAction("run.begin", { id: "shot.frame" });
		try {
			if (existing) {
				commitManualCameraFraming();
				if (Number.isFinite(nextFov)) runStudioAction("shot.setLens", { fovDeg: nextFov });
			} else {
				manualCameraOverrideRef.current = true;
				if (runStudioAction("shot.create")?.ok !== false) manualCameraOverrideRef.current = false;
			}
			if (cameraPresetId !== undefined) runStudioAction("stage.setFilmback", { cameraPresetId });
		} finally { if (tx?.txId) runStudioAction("run.commit", { txId: tx.txId }); }
	}
	function framingTarget() {
		const picked = selectedSceneObject && !isEffectivelyHidden(selectedSceneObject, sceneObjects, characters) && objectBound?.(selectedSceneObject);
		if (picked) return { x: picked.center.x, y: picked.center.y, z: picked.center.z, height: Math.max(picked.reach * 2, 0.5), fromObject: true };
		const sub = subjectsCenter(cameraSubjectsAt(shotAtFrame(shots, tlFrame), tlFrame));
		return sub ? { x: sub.x, y: sub.y ?? 0, z: sub.z, height: SUBJECT_HEIGHT_M } : { x: 0, y: 0, z: 0, height: SUBJECT_HEIGHT_M };
	}
	function applyPreset(key) {
		const framed = presetFraming(key, framingTarget(), filmback);
		if (!framed) return;
		if (framed.presetKey) {
			// A remount of the canvas puts the camera back here.
			shotCameraPosRef.current = framed.pos;
			setPreset(framed.presetKey);
		}
		commitFraming(framed);
	}
	function recenterShot() {
		const cam = shotCamRef.current, lens = cam?.fov || fovDeg;
		const picked = selectedSceneObject && !isEffectivelyHidden(selectedSceneObject, sceneObjects, characters) && objectBound?.(selectedSceneObject);
		if (picked) { commitFraming(boundFraming(picked.center, picked.reach, lens, preset)); return; }
		if (subjectsCenter(cameraSubjectsAt(shotAtFrame(shots, tlFrame), tlFrame))) { applyPreset(preset); return; }
		const bounds = sceneBounds?.();
		if (bounds) commitFraming(boundFraming(bounds.target, bounds.radius, lens, preset));
		else setToast(ko("Nothing in the scene to frame.", "프레임할 대상이 장면에 없어요.", "场景中没有可构图的对象。"));
	}
	const { framingOf, followTargets } = createFollowTargets({ shots, sceneObjects, source, look, shotCamRef, cast: cameraSubjects.cast, runStudioAction,
		holdPoint: row => heldAim(row, { cameraSubjects, cameraReadoutAt, shotCamRef }) });
	function captureCamera({ shotId }) {
		const at = playbackFrame(), row = shots.find(item => item.id === shotId), cam = shotCamRef.current;
		if (!cam) return;
		const { yaw, pitch } = look.current;
		manualCameraOverrideRef.current = true;
		if (!row) return;
		if (row.camera.mode === "rail" && row.camera.cameraRail) {
			const schedule = resolveRailSchedule({ railFollow: row.camera.railFollow, cameraRail: row.camera.cameraRail, frameCount: Math.max(0, Math.round(row.endFrame - row.startFrame) + 1) });
			if (railCameraOwner({ followEnabled: true, railUsable: isRailUsable(row.camera.cameraRail), schedule, frame: at - row.startFrame }) === RAIL_OWNER_KEYS) {
				runStudioAction("shot.setFraming", { shotId }); return;
			}
			const shown = railCameraAt(shotId, at);
			if (!shown?.camera) {
				manualCameraOverrideRef.current = false;
				setToast(ko("This rail has no active camera path at this frame.", "이 프레임에는 활성 레일 카메라 경로가 없어요.", "此帧没有激活的轨道摄影机路径。"));
				return;
			}
			const turn = railHandTurn(shown, cam.position, { yaw, pitch }, null);
			if (turn) { manualCameraOverrideRef.current = turn.hold; if ("head" in turn) changeActiveCamera({ head: turn.head }, shotId); return; }
			const rendered = sampleAt(playbackScene, row, at).camera ?? shown.camera;
			const delta = { x: cam.position.x - shown.camera.pos.x, y: cam.position.y - shown.camera.pos.y, z: cam.position.z - shown.camera.pos.z };
			const turned = Math.abs(yaw - rendered.yaw) > 1e-4 || Math.abs(pitch - rendered.pitch) > 1e-4;
			manualCameraOverrideRef.current = false;
			changeActiveCamera(shiftRailPatch(row.camera, delta, turned, shown, { yaw, pitch }), shotId);
		} else if (row.camera.mode === "follow") {
			const target = subjectsCenter(cameraSubjectsAt(row, at));
			if (!target) return;
			// It keeps a distance, a height, a side and a tilt; whatever else the hand did, the camera shows what the shot holds.
			manualCameraOverrideRef.current = false;
			changeActiveCamera({ followCam: framingOf(target, row) }, shotId);
		} else if (row.camera.mode === "keys") runStudioAction("shot.setFraming", { shotId });
	}
	return {
		WORLD: source?.world ?? DEFAULT_WORLD, cameraPos, setCameraPos, subjectVisible, setSubjectVisible, subjectVisibleRef,
		preset, applyPreset, recenterShot, fovDeg, setFovDeg, shotSeededRef, shotCameraPosRef, flyingRef,
		shotCameraSelected, cameraGizmoObject, changeShotCameraFromGizmo, setShotCameraTransform, cameraSubjects, cameraSubjectsAt,
		framingSubject, shot, moveSequence, captureCurrentFraming, captureCamera, followTargets, subjectTrack, railCurve, showRail,
		followTrack, selectRailMark, setCraneSelectedIndex: selectRailMark, playbackScene, cameraReadoutAt,
		followCamActive, railRecording, startCameraPerformance: () => cameraPerformance.start(),
		stopCameraPerformance: () => cameraPerformance.stop(), cameraPerformanceRecording: cameraPerformance.active,
		finishCameraMove: end => { setMovePlaying(false); setFovState(end); },

		/** The view is one flown by hand that no key holds (yet). */
		cameraHeld: () => manualCameraOverrideRef.current,
		shotCameraTransform: { ...cameraPos, pitch: THREE.MathUtils.radToDeg(look.current.pitch), yaw: THREE.MathUtils.radToDeg(look.current.yaw), roll: THREE.MathUtils.radToDeg(look.current.roll ?? 0), tick: cameraLookTick },
	};
}
