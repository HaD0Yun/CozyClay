// Clicks that are legitimate no-ops say why, beside the control (#1435). ui:dead_click no_effect was led by the
// viewport's Move/Rotate tool (a click on the tool that is already on: Move is on from the start, and its gizmo only
// shows on a selected object) and the shot's key strip in crane mode (a click outside the rail's follow range, or a
// graph that already has its 8 points). Both did nothing and said nothing.
import { ko } from "./locale.js";
import { hintNear } from "./friction-hint.js";

const MAX_CRANE_POINTS = 8; // shots.js addActiveCranePoint

const TOOL_ON = {
	move: () => ko("Move is on: select an object, then drag its arrows", "이동 도구가 켜져 있어요. 오브젝트를 선택한 뒤 화살표를 끌어 옮기세요", "移动工具已开启：先选择对象，再拖动箭头"),
	rotate: () => ko("Rotate is on: select an object, then drag its rings", "회전 도구가 켜져 있어요. 오브젝트를 선택한 뒤 고리를 끌어 돌리세요", "旋转工具已开启：先选择对象，再拖动圆环"),
	scale: () => ko("Scale is on: select an object, then drag its handles", "크기 도구가 켜져 있어요. 오브젝트를 선택한 뒤 핸들을 끌어 조절하세요", "缩放工具已开启：先选择对象，再拖动手柄"),
};
const CAMERA_TOOL_ON = {
	move: () => ko("Move camera is on: select the camera, then drag its arrows", "카메라 이동이 켜져 있어요. 카메라를 선택한 뒤 화살표를 끄세요", "摄像机移动已开启：先选择摄像机，再拖动箭头"),
	rotate: () => ko("Rotate camera is on: select the camera, then drag its rings", "카메라 회전이 켜져 있어요. 카메라를 선택한 뒤 고리를 끄세요", "摄像机旋转已开启：先选择摄像机，再拖动圆环"),
};

/** The hint for a click on a tool that is already on, or null (`mode` the workflow mode). */
function activeToolHint(toolId, mode) {
	return ((mode === "camera" ? CAMERA_TOOL_ON : mode === "scene" ? TOOL_ON : {})[toolId])?.() ?? null;
}

/** A viewport tool click (ViewportToolbar.jsx): pick the tool, or, when it is already on, say how to use it. */
export function clickTool(tool, element, mode) {
	if (tool.refused) return;
	if (!tool.active) return tool.pick();
	const text = activeToolHint(tool.id, mode);
	if (text) hintNear(element, text);
}

/** Why a crane-strip click at `frameInShot` adds no point, or null when it can (timeline.jsx addShotPointFromBlock). */
export function craneClickRefusal(shot, frameInShot, range) {
	if (frameInShot < range.start || frameInShot > range.end) {
		const from = shot.startFrame + Math.round(range.start), to = shot.startFrame + Math.round(range.end);
		return ko(`Crane points go inside the rail's follow range: frames ${from}–${to}`, `크레인 점은 레일 따라가기 범위 안에만 놓여요: ${from}–${to}프레임`, `摇臂点只能放在轨道跟随范围内：第 ${from}–${to} 帧`);
	}
	// A full graph still lets a click pick the point it lands on (shots.js: within 0.02 of t), so only a miss is refused.
	const points = shot.camera?.craneHeight?.points ?? [], t = (frameInShot - range.start) / Math.max(1, range.end - range.start);
	if (points.length >= MAX_CRANE_POINTS && !points.some((point) => Math.abs(point.t - t) < 0.02)) {
		return ko(`The crane graph is full (${MAX_CRANE_POINTS} points): select a middle point and press Remove point`, `크레인 그래프가 가득 찼어요(${MAX_CRANE_POINTS}점). 중간 점을 선택하고 점 삭제를 누르세요`, `摇臂曲线已满（${MAX_CRANE_POINTS} 个点）：选择一个中间点后点“Remove point”`);
	}
	return null;
}

/** Say `text` beside `element` (re-exported so the timeline imports one module). */
export const hintBeside = (element, text) => hintNear(element, text);
