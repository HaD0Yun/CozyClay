import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { Vector3Row } from "../ui.jsx";
import { shotAtFrame } from "../cuts.js";
import { useStudioPlaybackFrame, useStudioShell } from "../shell/studio-shell-context.js";

// The shot camera's Transform, the same Position / Rotation rows every scene
// object shows. Edits go through the gizmo's own path (setShotCameraTransform),
// so typing, scrubbing and dragging all commit the same manual framing.
// Rotation X is the tilt, Y the pan; Z is the roll, editable on keyed shots
// and locked with a reason where a rail, follow camera, or uncut frame owns it.
export default function CameraTransformPanel({ isCameraSelection }) {
	const { cameraReadoutAt, cameraHeld, shotCameraTransform, setShotCameraTransform, shots } = useStudioShell();
	const frame = useStudioPlaybackFrame();
	const camera = (cameraHeld?.() ? null : cameraReadoutAt(frame).transform) ?? shotCameraTransform;
	if (!camera) return null;
	const currentShot = shotAtFrame(shots, frame);
	const canEditRoll = currentShot?.camera?.mode === "keys";
	const rollLockReason = currentShot
		? ko("Roll is locked on rail and follow shots; switch to camera keys to edit it.", "레일·팔로우 샷에서는 롤이 잠겨 있어요. 편집하려면 키프레임 카메라를 사용하세요.", "轨道和跟随镜头中横滚已锁定；切换到关键帧摄影机即可编辑。")
		: ko("Add a shot to edit camera roll.", "카메라 롤을 편집하려면 샷을 추가하세요.", "添加镜头以编辑摄影机横滚。");
	const set = (patch) => setShotCameraTransform?.(patch);
	return (
		<Foldout hidden={!isCameraSelection} title={ko("Transform", "위치와 회전")}>
			<div data-testid="camera-transform">
				<Vector3Row
					label={ko("Position", "위치")}
					fields={[
						{ axis: "X", value: camera.x, step: 0.05, precision: 2, scrubRange: 5, onChange: (x) => set({ x }) },
						{ axis: "Y", value: camera.y, step: 0.05, precision: 2, scrubRange: 5, onChange: (y) => set({ y }) },
						{ axis: "Z", value: camera.z, step: 0.05, precision: 2, scrubRange: 5, onChange: (z) => set({ z }) },
					]}
				/>
				<Vector3Row
					label={ko("Rotation", "회전")}
					fields={[
						// A full scrub reaches the pitch limit, so straight down or up is one drag away.
						{ axis: "X", value: camera.pitch, step: 1, precision: 1, scrubRange: 90, onChange: (rotX) => set({ rotX }) },
						{ axis: "Y", value: camera.yaw, step: 1, precision: 1, scrubRange: 180, onChange: (rot) => set({ rot }) },
						canEditRoll
							? { axis: "Z", value: camera.roll, step: 1, precision: 1, scrubRange: 180, onChange: (rotZ) => set({ rotZ }) }
							: { axis: "Z", value: camera.roll, step: 1, precision: 1, disabled: true, title: rollLockReason },
					]}
				/>
			</div>
		</Foldout>
	);
}
