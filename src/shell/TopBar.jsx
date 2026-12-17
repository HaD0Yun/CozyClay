import { useStudioShell } from "./studio-shell-context.js";
import ProjectPanel from "../panels/ProjectPanel.jsx";
import MenuBar from "./MenuBar.jsx";
import { SaveState } from "./StatusBar.jsx";
import "./topbar.css";

export default function TopBar() {
	const { recState } = useStudioShell();
	return (
		<header className="topbar v2-topbar" data-rec-state={recState}>
			<MenuBar />
			<div className="topbar-spacer" />
		</header>
	);
}

// #570: the project heads the left column — its name opens the project menu,
// the line under it is the save state.
export function ProjectHead() {
	const { saveStatus } = useStudioShell();
	return (
		<div className="topbar-project studio-project-head">
			<ProjectPanel />
			<SaveState status={saveStatus} />
		</div>
	);
}
