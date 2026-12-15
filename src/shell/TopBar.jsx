import { useStudioShell } from "./studio-shell-context.js";
import ProjectPanel from "../panels/ProjectPanel.jsx";
import MenuBar from "./MenuBar.jsx";
import { SaveState } from "./StatusBar.jsx";
import "./topbar.css";

export default function TopBar({ preferences }) {
	const { recState } = useStudioShell();
	return (
		<header className="topbar v2-topbar" data-rec-state={recState}>
			<MenuBar preferences={preferences} />
			<div className="topbar-spacer" />
		</header>
	);
}

// #570: the project heads the left column — its name opens the project menu,
// the line under it is the save state.
export function ProjectHead() {
	const {
		projectMenuOpen, setProjectMenuOpen, projectDirty, projectName, projectStartupOpen,
		projectManifest, saveStatus,
	} = useStudioShell();
	return (
		<div className="topbar-project studio-project-head">
			<ProjectPanel
				projectMenuOpen={projectMenuOpen}
				setProjectMenuOpen={setProjectMenuOpen}
				projectDirty={projectDirty}
				projectName={projectName}
				projectStartupOpen={projectStartupOpen}
				projectManifest={projectManifest}
			/>
			<SaveState status={saveStatus} />
		</div>
	);
}
