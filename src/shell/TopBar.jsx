import { useStudioShell } from "./studio-shell-context.js";
import ProjectPanel from "../panels/ProjectPanel.jsx";
import MenuBar from "./MenuBar.jsx";
import { isProxyFigure } from "../scenes.js";
import { ko } from "../locale.js";
import "./topbar.css";

const MODES = [
	{ id: "scene", key: 1, label: () => ko("Stage", "배치", "布置") },
	{ id: "pose", key: 2, label: () => ko("Pose", "포즈", "姿势") },
	{ id: "camera", key: 3, label: () => ko("Camera", "카메라", "摄像机") },
];

/** One bar over every area: the menu, the project's name, and what the editor is set up for. */
export default function TopBar() {
	const { recState } = useStudioShell();
	return (
		<header className="topbar v2-topbar" data-rec-state={recState}>
			<MenuBar />
			<ProjectPanel />
			<ModeTabs />
		</header>
	);
}

function ModeTabs() {
	const { workflowMode, selectWorkflowMode, characters } = useStudioShell();
	const posable = characters.some((entry) => !isProxyFigure(entry));
	return (
		<div className="mode-tabs" role="tablist" aria-label={ko("Mode", "모드", "模式")}>
			{MODES.map(({ id, key, label }) => {
				const refused = id === "pose" && !posable;
				return (
					<button type="button" role="tab" key={id} data-mode={id} aria-selected={workflowMode === id} aria-disabled={refused || undefined}
						title={refused ? ko("Add a character to pose it", "인물을 추가하면 포즈를 잡을 수 있어요", "添加角色后可调整姿势") : `${label()} (${key})`}
						onClick={() => { if (!refused && workflowMode !== id) selectWorkflowMode(id); }}>
						{label()}
					</button>
				);
			})}
		</div>
	);
}
