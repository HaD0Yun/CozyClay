import RailFocus from "../scene-node/RailFocus.jsx";
import { RecordingTools } from "../scene-node/CameraTools.jsx";
import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { Field } from "../ui.jsx";
import { sceneObjectNameDisplayKo } from "../stage-labels-ko.js";
import { useStudioPlaybackFrame, useStudioShell } from "../shell/studio-shell-context.js";
import { focusDistance } from "../camera-optics.js";
import { formatLens } from "../shot.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import CameraTransformPanel from "./CameraTransformPanel.jsx";
import { CameraFollowControls, RailAimFeelControls } from "./CameraRailControls.jsx";

export default function CameraPanel({ isCameraSelection, shot: sceneShot, moveSequence, cameraKeys, activeShot }) {
	const { startCameraPerformance, stopCameraPerformance, cameraPerformanceRecording, characters, sceneObjects, shotsDomain, runStudioAction, followTargets, cameraReadoutAt } = useStudioShell();
	const frame = useStudioPlaybackFrame();
	const readout = cameraReadoutAt(frame);
	const shot = readout.shot ?? sceneShot;
	const optics = activeShot?.optics ?? { shiftX: 0, shiftY: 0, focusTargetId: null };
	const setOptics = patch => activeShot && runStudioAction("shot.setOptics", { shotId: activeShot.id, optics: { ...optics, ...patch } });
	const focusId = optics.focusTargetId;
	const rail = activeShot?.camera?.mode === "rail";
	const focusCharacter = characters.find(entry => entry.id === focusId);
	const focusObject = sceneObjects.find(entry => entry.id === focusId);
	const cameraPosition = readout.camera?.pos ?? shotsDomain.state().camera?.position;
	const focusTarget = focusCharacter ? { x: focusCharacter.x, y: 1.3 * bodyScale(focusCharacter), z: focusCharacter.z }
		: focusObject ? { x: focusObject.x, y: (focusObject.y ?? 0) + (focusObject.height ?? 0) / 2, z: focusObject.z } : null;
	const focusMeters = focusDistance(cameraPosition, focusTarget);
	// Transform first, as on every scene object, then the camera's own controls.
	return (<>
<CameraTransformPanel isCameraSelection={isCameraSelection} />
<Foldout hidden={!isCameraSelection} title={ko("Shooting", "촬영", "拍摄")}>
						<div className="readout v2-details-readout">
						<span title={ko("camera to subject", "카메라와 피사체 거리")}><small>{ko("Distance", "거리")}</small> {shot.distance.toFixed(2)} m</span>
						<span title={ko("focal length on the cropped filmback", "크롭된 필름백 기준 초점 거리", "裁切画幅上的焦距")}><small>{ko("Lens", "렌즈")}</small> {formatLens(shot.focalMm)}</span>
						<span title={ko("angle relative to the subject's eyes", "피사체 눈높이 기준 각도")}><small>{ko("Angle", "각도")}</small> {shot.elevationDeg.toFixed(0)}°</span>
						</div>
						{<RailFocus shot={activeShot} />}
						{moveSequence && !(rail) ? (
							<div className="move-slate v2-details-value-box" title={moveSequence.displaySlate}>
								{ko(`${cameraKeys.length} camera keys`, `카메라 키 ${cameraKeys.length}개`, `${cameraKeys.length} 个摄像机关键帧`)} · {moveSequence.spanS}{ko("s", "초")}
							</div>
						) : null}

						<h3 className="move-head v2-details-subsection-title">{ko("Follow cam", "팔로우 카메라")}</h3>
						<p className="camera-editor-pointer">
							{activeShot
									? ko(`Editing ${activeShot.name} in the timeline's camera bar below.`, `아래 타임라인의 카메라 막대에서 ${activeShot.name}을(를) 편집 중입니다.`, `正在下方时间轴的摄像机条中编辑 ${activeShot.name}。`)
								: ko("Select a Shot block below to edit its camera.", "아래에서 샷 블록을 선택하면 카메라를 편집할 수 있습니다.")}
						</p>
						{activeShot && <CameraFollowControls shot={activeShot} characters={characters} sceneObjects={sceneObjects} shown={readout.camera} runStudioAction={runStudioAction} followTargets={followTargets} />}

						<RecordingTools settings={rail && <RailAimFeelControls disabled={cameraPerformanceRecording} />}>
							<button type="button" className="btn full" data-testid="camera-performance-record" disabled={!activeShot}
								aria-pressed={cameraPerformanceRecording}
								onClick={cameraPerformanceRecording ? stopCameraPerformance : startCameraPerformance}>
								{rail
									? cameraPerformanceRecording ? ko("Discard recording", "녹화 취소", "放弃录制") : activeShot.camera.aimTake ? ko("Record aim again", "시선 다시 녹화", "重新录制朝向") : ko("Record aim", "시선 녹화", "录制朝向")
									: cameraPerformanceRecording ? ko("Stop + save keys", "정지 + 키 저장") : ko("Record walk camera", "걸으면서 녹화")}
							</button>
						</RecordingTools>
						{rail && activeShot.camera.aimTake && <button type="button" className="btn full" data-testid="camera-take-discard" disabled={cameraPerformanceRecording}
							onClick={() => runStudioAction("shot.setCamera", { shotId: activeShot.id, patch: { aimTake: null } })}>
							{ko("Discard take", "촬영본 삭제", "放弃此条")}
						</button>}
						<p className="inspector-hint">{rail
							? ko("Move the mouse to aim while the rail plays. Ends at the rail end; Esc discards this recording. Lens and roll stay unchanged.", "레일 재생 중 마우스로 시선을 조작합니다. 레일 끝에서 저장되며 Esc는 녹화를 취소합니다. 렌즈와 롤은 유지됩니다.", "轨道播放时移动鼠标控制朝向。到达轨道末端时保存；Esc 放弃本次录制。镜头和横滚保持不变。")
							: ko("Enters Look through. Right-drag and WASD record the shot; Stop writes one undo step.", "샷 시점으로 전환됩니다. 오른쪽 드래그·WASD로 촬영하고 정지하면 한 번의 실행 취소로 저장됩니다.")}</p>

						<h3 className="move-head v2-details-subsection-title">{ko("Optics", "렌즈 이동과 초점")}</h3>
						<div className="v2-details-grid-2">
							<Field label={ko("Shift X", "좌우 이동")}><input type="number" min="-0.5" max="0.5" step="0.01" value={optics.shiftX ?? 0} disabled={!activeShot}
								onChange={event => setOptics({ shiftX: Number(event.target.value) })} /></Field>
							<Field label={ko("Shift Y", "상하 이동")}><input type="number" min="-0.5" max="0.5" step="0.01" value={optics.shiftY ?? 0} disabled={!activeShot}
								onChange={event => setOptics({ shiftY: Number(event.target.value) })} /></Field>
						</div>
						<Field label={ko("Focus target", "초점 대상")}>
							<select value={focusId ?? ""} disabled={!activeShot} onChange={event => setOptics({ focusTargetId: event.target.value || null })}>
								<option value="">{ko("None", "없음")}</option>
								{characters.map(entry => <option key={entry.id} value={entry.id}>{entry.name ?? entry.id}</option>)}
								{sceneObjects.map(entry => <option key={entry.id} value={entry.id}>{sceneObjectNameDisplayKo(entry.name) ?? entry.id}</option>)}
							</select>
						</Field>
						{focusMeters !== null && <p className="inspector-hint" data-testid="focus-distance">{ko(`Focus distance ${focusMeters.toFixed(2)} m · included in review burn-in`, `초점 거리 ${focusMeters.toFixed(2)} m · 리뷰 번인에 포함`)}</p>}

					</Foldout>
	</>);
}
