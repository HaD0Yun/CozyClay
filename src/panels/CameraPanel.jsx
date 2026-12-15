import { SCENE_NODE } from "../scene-node/mode.js";
import RailFocus from "../scene-node/RailFocus.jsx";
import { RecordingTools } from "../scene-node/CameraTools.jsx";
import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { Field } from "../ui.jsx";
import { VIDEO_MODEL_PRESETS } from "../model-presets.js";
import { useBus } from "../app-context.js";
import { useStudioPlaybackFrame, useStudioShell } from "../shell/studio-shell-context.js";
import { focusDistance } from "../camera-optics.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import CameraTransformPanel from "./CameraTransformPanel.jsx";
import { CameraFollowControls, RailAimFeelControls } from "./CameraRailControls.jsx";

export default function CameraPanel({ isCameraSelection, shot: sceneShot, moveSequence, cameraKeys, activeShot }) {
	const { run } = useBus();
	const { startCameraPerformance, stopCameraPerformance, cameraPerformanceRecording, characters, sceneObjects, shotsDomain, runStudioAction, cameraReadoutAt } = useStudioShell();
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
<Foldout hidden={!isCameraSelection} title={ko("Camera", "카메라")}>
						<div className="readout v2-details-readout">
						<span title={ko("camera to subject", "카메라와 피사체 거리")}><small>{ko("Distance", "거리")}</small> {shot.distance.toFixed(2)} m</span>
						<span title={ko("nearest prime on the cropped filmback", "크롭된 필름백 기준 가장 가까운 단렌즈")}><small>{ko("Lens", "렌즈")}</small> {shot.focalMm} mm</span>
						<span title={ko("angle relative to the subject's eyes", "피사체 눈높이 기준 각도")}><small>{ko("Angle", "각도")}</small> {shot.elevationDeg.toFixed(0)}°</span>
						</div>
						{!SCENE_NODE && <h3 className="move-head v2-details-subsection-title">{ko("Move keys", "움직임 키")}</h3>}
						{SCENE_NODE && <RailFocus shot={activeShot} />}
						{moveSequence && !(SCENE_NODE && rail) ? (
							<div className="move-slate v2-details-value-box" title={SCENE_NODE ? moveSequence.displaySlate : ko("derived from the keyframings, not chosen from a list", "목록에서 고른 값이 아니라 키프레임에서 계산된 움직임입니다")}>
								{SCENE_NODE ? ko(`${cameraKeys.length} camera keys`, `카메라 키 ${cameraKeys.length}개`, `${cameraKeys.length} 个摄像机关键帧`) : moveSequence.displaySlate} · {moveSequence.spanS}{ko("s", "초")}
							</div>
						) : SCENE_NODE ? null : (
							<p className="inspector-hint v2-details-hint">
								{cameraKeys.length === 1
									? ko(`Locked-off hold from frame ${cameraKeys[0].frame}. Click the empty lower strip of a Shot block to add a move.`, `${cameraKeys[0].frame}프레임부터 고정 카메라입니다. 샷 블록 아래 빈 줄을 클릭하면 움직임을 추가합니다.`, `从第 ${cameraKeys[0].frame} 帧起为固定机位。点击镜头块下方的空白条即可添加运动。`)
									: ko("Click a Shot block's lower strip to key the current framing at that frame.", "샷 블록 아래 빈 줄을 클릭하면 해당 프레임에 현재 프레이밍을 저장합니다.")}
							</p>
						)}

						<h3 className="move-head v2-details-subsection-title">{ko("Follow cam", "팔로우 카메라")}</h3>
						<p className="camera-editor-pointer">
							{activeShot
									? ko(`Editing ${activeShot.name} in the timeline's camera bar below.`, `아래 타임라인의 카메라 막대에서 ${activeShot.name}을(를) 편집 중입니다.`, `正在下方时间轴的摄像机条中编辑 ${activeShot.name}。`)
								: ko("Select a Shot block below to edit its camera.", "아래에서 샷 블록을 선택하면 카메라를 편집할 수 있습니다.")}
						</p>
						{activeShot && <CameraFollowControls shot={activeShot} characters={characters} sceneObjects={sceneObjects} shown={readout.camera} runStudioAction={runStudioAction} />}

						{!SCENE_NODE && <h3 className="move-head v2-details-subsection-title">{ko("Camera performance", "퍼포먼스")}</h3>}
						<RecordingTools settings={rail && <RailAimFeelControls disabled={cameraPerformanceRecording} />}>
							<button type="button" className="btn full" data-testid="camera-performance-record" disabled={!activeShot}
								aria-pressed={cameraPerformanceRecording}
								onClick={cameraPerformanceRecording ? stopCameraPerformance : startCameraPerformance}>
								{rail
									? cameraPerformanceRecording ? ko("Discard recording", "녹화 취소", "放弃录制") : activeShot.camera.aimTake ? ko("Record aim again", "시선 다시 녹화", "重新录制朝向") : ko("Record aim", "시선 녹화", "录制朝向")
									: cameraPerformanceRecording ? ko("Stop + save keys", "정지 + 키 저장") : ko("Record walk camera", "Walk 녹화")}
							</button>
						</RecordingTools>
						{rail && activeShot.camera.aimTake && <button type="button" className="btn full" data-testid="camera-take-discard" disabled={cameraPerformanceRecording}
							onClick={() => runStudioAction("shot.setCamera", { shotId: activeShot.id, patch: { aimTake: null } })}>
							{ko("Discard take", "촬영본 삭제", "放弃此条")}
						</button>}
						<p className="inspector-hint">{rail
							? ko("Move the mouse to aim while the rail plays. Ends at the rail end; Esc discards this recording. Lens and roll stay unchanged.", "레일 재생 중 마우스로 시선을 조작합니다. 레일 끝에서 저장되며 Esc는 녹화를 취소합니다. 렌즈와 롤은 유지됩니다.", "轨道播放时移动鼠标控制朝向。到达轨道末端时保存；Esc 放弃本次录制。镜头和横滚保持不变。")
							: ko("Enters Look through. Right-drag and WASD record the shot; Stop writes one undo step.", "샷 시점으로 전환됩니다. 오른쪽 드래그·WASD로 촬영하고 정지하면 한 번의 실행 취소로 저장됩니다.")}</p>

						<h3 className="move-head v2-details-subsection-title">{ko("Optics", "광학")}</h3>
						<div className="v2-details-grid-2">
							<Field label={ko("Shift X", "시프트 X")}><input type="number" min="-0.5" max="0.5" step="0.01" value={optics.shiftX ?? 0} disabled={!activeShot}
								onChange={event => setOptics({ shiftX: Number(event.target.value) })} /></Field>
							<Field label={ko("Shift Y", "시프트 Y")}><input type="number" min="-0.5" max="0.5" step="0.01" value={optics.shiftY ?? 0} disabled={!activeShot}
								onChange={event => setOptics({ shiftY: Number(event.target.value) })} /></Field>
						</div>
						<Field label={ko("Focus target", "초점 대상")}>
							<select value={focusId ?? ""} disabled={!activeShot} onChange={event => setOptics({ focusTargetId: event.target.value || null })}>
								<option value="">{ko("None", "없음")}</option>
								{characters.map(entry => <option key={entry.id} value={entry.id}>{entry.name ?? entry.id}</option>)}
								{sceneObjects.map(entry => <option key={entry.id} value={entry.id}>{entry.name ?? entry.id}</option>)}
							</select>
						</Field>
						{focusMeters !== null && <p className="inspector-hint" data-testid="focus-distance">{ko(`Focus distance ${focusMeters.toFixed(2)} m · included in review burn-in`, `초점 거리 ${focusMeters.toFixed(2)} m · 리뷰 번인에 포함`)}</p>}

						{!SCENE_NODE && <>
							<h3 className="move-head v2-details-subsection-title">{ko("Target model", "타깃 모델")}</h3>
							<p className="inspector-hint v2-details-hint">
								{ko("The timeline flags this shot when the cut runs past the model's clip length or leaves its delivery ratios. Nothing is re-timed or re-cropped.", "컷 길이나 화면 비율이 모델 한계를 벗어나면 타임라인이 표시해줘요. 자동으로 재조정하지는 않습니다.")}
							</p>
							<Field label={ko("Cut for", "맞출 모델")}>
								<select
									data-shot-target-model
									aria-label={ko("Target video model", "타깃 영상 모델")}
									disabled={!activeShot}
									value={activeShot?.targetModel ?? ""}
									onChange={(event) => run('shot.set', { id: activeShot.id, set: { targetModel: event.target.value || null } })}
								>
									<option value="">{ko("None", "없음")}</option>
									{VIDEO_MODEL_PRESETS.map((entry) => (
										<option key={entry.id} value={entry.id}>{entry.name}</option>
									))}
								</select>
							</Field>
						</>}
					</Foldout>
	</>);
}
