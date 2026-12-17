import { ko } from "../locale.js";

const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform ?? "");
export const MOD = MAC ? "⌘" : "Ctrl+";
export const SHIFT = MAC ? "⇧" : "Shift+";

const HOTKEYS = [
	["1 2 3", ko("Stage / Pose / Camera", "배치 / 포즈 / 카메라", "布景 / 姿势 / 摄像机")],
	["W E R", ko("Move / rotate / scale (outside Pose)", "이동 / 회전 / 크기 조절 (포즈 모드 제외)", "非姿势模式下移动 / 旋转 / 缩放")],
	["F", ko("Frame the selection", "선택 항목으로 화면 맞춤")],
	["Space", ko("Play / pause", "재생 / 일시정지")],
	["J", ko("Next frame", "다음 프레임", "下一帧")],
	["K", ko("Previous frame (outside Pose)", "이전 프레임 (포즈 모드 제외)", "非姿势模式下回到上一帧")],
	["K", ko("Key pose and position (Pose mode)", "포즈와 위치 키 저장 (포즈 모드)", "姿势模式下为姿势和位置设置关键帧")],
	[`${SHIFT}K`, ko("Remove key (Pose mode)", "키 삭제 (포즈 모드)", "姿势模式下删除关键帧")],
	[`${MOD}Z`, ko("Undo", "실행 취소")],
	[`${SHIFT}${MOD}Z`, ko("Redo", "다시 실행")],
	[`${MOD}S`, ko("Save", "저장")],
	[`${MOD}E`, ko("Export keyframe pack", "키프레임 팩 내보내기")],
	[`${MOD}D`, ko("Duplicate object", "오브젝트 복제")],
	["Delete", ko("Delete the selection", "선택 항목 삭제")],
];

export default function ReadonlyHotkeys({ preferences = false }) {
	return (
		<dl
			className={preferences ? "v2-preferences__hotkeys" : "menubar-dialog-body menubar-shortcuts"}
			data-testid={preferences ? "preferences-hotkeys" : undefined}
			style={preferences ? { margin: 0, gridTemplateColumns: "repeat(auto-fit, minmax(min(100%, 240px), 1fr))" } : undefined}
		>
			{HOTKEYS.map(([keys, label]) => (
				<div className={preferences ? "v2-preferences__hotkey" : "menubar-shortcut"} key={label}>
					<dt>{label}</dt>
					<dd style={{ margin: 0, whiteSpace: "nowrap" }}><kbd>{keys}</kbd></dd>
				</div>
			))}
		</dl>
	);
}
