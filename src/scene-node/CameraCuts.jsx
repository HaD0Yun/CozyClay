import { useState } from "react";
import { ko } from "../locale.js";
import { readStored, writeStored } from "../shell/dock-storage.js";
import ToolLabel from "./ToolLabel.jsx";
import { SCENE_NODE } from "./mode.js";

const COLLAPSED_KEY = "cozyclay.scene.cameraCutsCollapsed";

// A view preference. Keep the expanded dock height and scene document intact.
export function useCameraCuts(visible, resizing) {
	const [saved, setSaved] = useState(() => SCENE_NODE && readStored(COLLAPSED_KEY) === "1");
	const collapsed = visible && saved && !resizing;
	function change(next) {
		setSaved(next);
		writeStored(COLLAPSED_KEY, next ? "1" : "0");
	}
	const control = SCENE_NODE && (
		<button type="button" className="tl-track-chip camera scene-cuts-toggle"
			data-lane-label="Camera Cuts" data-testid="scene-camera-cuts-toggle"
			aria-expanded={!collapsed} onClick={() => change(!collapsed)}
			title={collapsed ? ko("Show shot thumbnails", "컷 썸네일 표시", "显示镜头缩略图")
				: ko("Hide shot thumbnails", "컷 썸네일 숨기기", "隐藏镜头缩略图")}>
			<ToolLabel icon="chevron" />
			{ko("Camera Cuts", "카메라 컷")}
		</button>
	);
	return { collapsed, control, expand: () => change(false) };
}
