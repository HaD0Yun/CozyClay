import { useStudioShell } from "./studio-shell-context.js";
import ProjectPanel from "../panels/ProjectPanel.jsx";
import MenuBar from "./MenuBar.jsx";
import { SaveState } from "./StatusBar.jsx";
import { SCENE_NODE } from "../scene-node/mode.js";
import "./topbar.css";

// 2a top bar: File/Edit/Window/Help. The MCP state is no longer shown; its
// element stays hidden so the live workspace handle (data-live-workspace)
// remains readable by the agent harness and QA. Motion is authored by the
// agent (motion.compile), so there is no generate button. Save and Export live in File (G7). #570: the project name
// and its save state head the left column (ProjectHead below).
export default function TopBar({ preferences }) {
	const { UpdateChip, recState, liveHubStatus, liveWorkspaceHandle } = useStudioShell();
	const connected = liveHubStatus === "connected";
	return (
		<header className="topbar v2-topbar" data-rec-state={recState}>
			<MenuBar preferences={preferences} />
			<div className="topbar-spacer" />
			{!SCENE_NODE && UpdateChip && <UpdateChip />}
			<span
				hidden
				style={{ display: "none" }}
				className={"topbar-mcp" + (liveWorkspaceHandle ? " live-workspace-handle" : "")}
				data-state={connected ? "connected" : "disconnected"}
				data-live-workspace={liveWorkspaceHandle || undefined}
				title={liveWorkspaceHandle || undefined}
			>
				<i className="topbar-mcp-dot" aria-hidden="true" />
			</span>
		</header>
	);
}

// #570: the project heads the left column — its name opens the project menu,
// the line under it is the save state.
export function ProjectHead() {
	const {
		GuestStart, projectMenuOpen, setProjectMenuOpen, projectDirty, projectName, projectStartupOpen,
		projectManifest, saveStatus,
	} = useStudioShell();
	return (
		<div className="topbar-project studio-project-head">
			<ProjectPanel
				GuestStart={GuestStart}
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
