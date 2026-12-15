import { Box3, Vector3 } from "three";
import { useState } from "react";
import { railFromKeys } from "../keyed-rail.js";
import { ko } from "../locale.js";
import { useStudioShell } from "../shell/studio-shell-context.js";
import { editorAspect } from "./editor-aspect.js";
import ToolLabel from "./ToolLabel.jsx";

// The shot camera is often behind the editor. Move only the editor to an
// elevated broadside view, so even a straight push shows separate handles.
export default function RailFocus({ shot }) {
	const { aimEditor, editorCamRef, mainPaneRef, runStudioAction, selectWorkflowMode, workflowMode,
		enterShotLook, exitShotLook, lookThroughShot, setTlPlaying } = useStudioShell();
	const [previous, setPrevious] = useState(null);
	const camera = shot?.camera;
	if (!camera) return null;
	const focused = previous?.id === shot.id && !lookThroughShot;
	const existing = camera.mode === "rail" && camera.cameraRail;
	const patch = !existing && camera.mode === "keys" && !camera.cameraRail && !shot.subjectIds?.length && railFromKeys(shot);
	if (!existing && !patch) return null;
	function edit() {
		const view = editorCamRef.current;
		if (!view) return;
		if (focused) {
			aimEditor(previous.position, previous.target);
			if (previous.lookThroughShot) enterShotLook();
			else selectWorkflowMode(previous.mode);
			setPrevious(null);
			return;
		}
		const position = view.position.clone();
		const origin = previous && !lookThroughShot ? previous
			: { position, target: view.getWorldDirection(new Vector3()).add(position), mode: workflowMode, lookThroughShot };
		setPrevious({ ...origin, id: shot.id });
		if (lookThroughShot) exitShotLook();
		else setTlPlaying(false);
		selectWorkflowMode("camera");
		if (patch) runStudioAction("shot.setCamera", { shotId: shot.id, patch: { ...patch, railFollow: null } });
		const { cameraRail, craneHeight } = patch || camera;
		const box = new Box3();
		for (const { x, z } of cameraRail) box.expandByPoint(new Vector3(x, 0, z));
		const heights = craneHeight?.points.map(p => p.height) ?? [camera.followCam.height];
		box.min.y = Math.min(...heights);
		box.max.y = Math.max(...heights);
		const target = box.getCenter(new Vector3()), size = box.getSize(new Vector3());
		const aspect = editorAspect(view, mainPaneRef.current);
		const distance = Math.max(1.5, size.length() * 0.73 / (Math.tan(view.fov * Math.PI / 360) * Math.min(1, aspect)));
		const offset = size.x >= size.z ? new Vector3(0.15, 0.55, 1) : new Vector3(1, 0.55, 0.15);
		aimEditor(offset.setLength(distance).add(target), target);
	}
	return <button type="button" className="btn full scene-edit-rail" data-testid="scene-edit-rail" aria-pressed={focused} onClick={edit}>
		{focused ? <><ToolLabel icon="back" />{ko("Back to scene", "장면으로", "返回场景")}</>
			: <><ToolLabel icon="path" />{ko("Edit rail", "레일 편집", "编辑轨道")}</>}
	</button>;
}
