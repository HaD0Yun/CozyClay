import { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ko } from "../locale.js";
import { loadRecentProjects, removeRecentProject } from "../project.js";
import { earlierWork } from "../scene-node/source-session.js";
import { useStudioShell } from "../shell/studio-shell-context.js";
import "./details.css";

export function RecentProjects({ close }) {
	const { runStudioAction } = useStudioShell();
	const [recent, setRecent] = useState([]), [earlier] = useState(() => earlierWork());
	useEffect(() => { void loadRecentProjects().then(setRecent); }, []);
	if (!recent.length && !earlier) return null;
	const label = ko("Recent work", "최근 작업");
	return <div role="group" aria-label={label} className="project-recent">
		<div className="project-recent-label">{label}</div>
		{recent.map(({ handle, name }) => <div className="project-recent-row" key={name}>
			<button type="button" role="menuitem" className="menubar-item" title={handle.name || name}
				onClick={() => { close(); runStudioAction("project.open", { handle }); }}>
				<span>{name}</span>
			</button>
			<button type="button" role="menuitem" className="menubar-item project-forget"
				title={ko("Remove from list", "목록에서 제거")} aria-label={ko("Remove from list", "목록에서 제거") + " · " + name}
				onClick={async event => {
					const row = event.currentTarget.parentElement;
					const adjacent = row.nextElementSibling ?? row.previousElementSibling;
					(adjacent?.querySelector("button") ?? row.parentElement.previousElementSibling)?.focus();
					await removeRecentProject(name);
					setRecent(rows => rows.filter(row => row.name !== name));
				}}>×</button>
		</div>)}
		{earlier && <div className="project-recent-row">
			<button type="button" role="menuitem" className="menubar-item"
				title={ko("Work an earlier CozyClay kept in this browser. Opens as a copy.", "이전 버전 CozyClay가 이 브라우저에 저장한 작업이에요. 복사본으로 열어요.", "旧版 CozyClay 保存在此浏览器中的作品。将以副本打开。")}
				onClick={() => { close(); runStudioAction("project.open", { handle: earlier }); }}>
				<span>{earlier.name} · CozyClay 3</span>
			</button>
		</div>}
	</div>;
}

function ProjectName({ name, finish }) {
	const [floating, setFloating] = useState(false);
	// File > New also works when the Outliner is folded or offscreen.
	const checkPlacement = useCallback(node => {
		if (node && !node.getClientRects().length) setFloating(true);
	}, []);
	const input = <input ref={checkPlacement} className="project-name-input" aria-label={ko("Project name", "프로젝트 이름", "项目名称")}
		defaultValue={name} autoFocus onFocus={event => event.target.select()} onBlur={event => finish(event.target.value)}
		onKeyDown={event => {
			if (event.nativeEvent.isComposing) return;
			if ((event.metaKey || event.ctrlKey) && event.code === "KeyS") event.currentTarget.blur();
			if (event.key !== "Escape" && event.key !== "Enter") return;
			event.preventDefault();
			if (event.key === "Escape") event.currentTarget.value = name;
			event.currentTarget.blur();
		}} />;
	if (!floating) return input;
	return createPortal(<div className="studio-project-head menubar-menu"
		style={{ position: "fixed", top: 28, left: 8, width: 224, minWidth: 0 }}>{input}</div>, document.body);
}

/** The project's name over its save state. Every file command is in the menu beside it (MenuBar.jsx). */
export default function ProjectPanel() {
	const { projectName, projectDirty, hostProjects, finishNaming } = useStudioShell();
	if (finishNaming && !hostProjects) return <ProjectName name={projectName} finish={finishNaming} />;
	return <div className="project-name">
		<span className="project-title" title={projectName}>{projectName}</span>
		{projectDirty && !hostProjects && <i className="project-dirty-dot" aria-label={ko("Unsaved changes", "저장되지 않은 변경사항")} />}
	</div>;
}
