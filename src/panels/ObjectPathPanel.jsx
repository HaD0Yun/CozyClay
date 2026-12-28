import { ko } from "../locale.js";
import { MAX_PATH_LEAN, pathMarks } from "../object-path.js";
import { useRouteView } from "../scene-node/use-route-view.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";
import { useStudioShell } from "../shell/studio-shell-context.js";
import { Vector3Row } from "../ui.jsx";
import Foldout from "./Foldout.jsx";

/** The path of the selected object, as the camera has its rail in Details: a view to edit it in, and how the object leans at
 * the picked dot. Drawing, height and speed are in the timeline, where the camera's are. */
export default function ObjectPathPanel() {
	const { selectedSceneObject, pathTarget, pathPointIndex, changeSceneObject, beginSceneTransaction, endSceneTransaction } = useStudioShell();
	const [focused, toggle] = useRouteView(pathTarget?.id);
	const path = selectedSceneObject && pathTarget?.path;
	if (!path) return null;
	const marks = pathMarks(path), mark = marks[pathPointIndex - 1];
	const lean = (key, title) => ({ axis: "°", value: mark?.[key] ?? 0, step: 1, precision: 1, scrubRange: MAX_PATH_LEAN, disabled: !mark,
		title: mark ? title : ko("Ends are always level; select a dot between them to lean the object there", "양 끝은 항상 수평이에요. 사이의 점을 선택하면 그 지점에서 기울일 수 있어요", "两端始终水平；选择中间的点即可在该处倾斜物体"),
		onChange: (value) => changeSceneObject(pathTarget.id, { path: { ...path, marks: marks.map((row) => row === mark ? { ...row, [key]: Math.max(-MAX_PATH_LEAN, Math.min(MAX_PATH_LEAN, value)) } : row) } }),
		onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction });
	return (
		<Foldout title={ko("Path", "경로", "路径")} defaultOpen>
			<button type="button" className="btn full scene-edit-rail" data-testid="scene-edit-path" aria-pressed={focused} onClick={() => toggle(() => ({ points: path.points }))}>
				{focused ? <><ToolLabel icon="back" />{ko("Back to scene", "장면으로", "返回场景")}</>
					: <><ToolLabel icon="path" />{ko("Edit path", "경로 편집", "编辑路径")}</>}
			</button>
			<Vector3Row label={ko("Bank", "좌우 기울기", "侧倾")} fields={[lean("bank", ko("Roll about the direction of travel; positive leans onto the right side", "진행 방향을 축으로 한 기울기; 양수는 오른쪽이 내려갑니다"))]} />
			<Vector3Row label={ko("Pitch", "앞뒤 기울기", "俯仰")} fields={[lean("pitch", ko("Nose up (positive) or down; the object holds this angle at the dot", "코가 위(양수) 또는 아래로 향하는 각도; 이 점에서 이 각도를 유지합니다", "机头朝上（正值）或朝下；物体在该点保持此角度"))]} />
		</Foldout>
	);
}
