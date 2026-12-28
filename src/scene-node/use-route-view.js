import { useState } from "react";
import { Box3, Vector3 } from "three";
import { useStudioShell } from "../shell/studio-shell-context.js";
import { editorAspect } from "./editor-aspect.js";

// The shot camera is often behind the editor. Move only the editor to an
// elevated broadside view, so even a straight push shows separate handles.
/** `[focused, toggle]` for the route called `id`. `toggle(route)` goes to it and comes back: `route()` gives the points it
 * runs through and the `mode` it is edited in (the one it is in when left out). */
export function useRouteView(id) {
	const { aimEditor, editorCamRef, mainPaneRef, selectWorkflowMode, workflowMode, enterShotLook, exitShotLook, lookThroughShot, setTlPlaying } = useStudioShell();
	const [previous, setPrevious] = useState(null);
	const focused = previous?.id === id && !lookThroughShot;
	function toggle(route) {
		const view = editorCamRef.current;
		if (!view) return;
		if (focused) {
			aimEditor(previous.position, previous.target);
			if (previous.lookThroughShot) enterShotLook();
			else if (previous.mode !== workflowMode) selectWorkflowMode(previous.mode);
			setPrevious(null);
			return;
		}
		const position = view.position.clone();
		const origin = previous && !lookThroughShot ? previous
			: { position, target: view.getWorldDirection(new Vector3()).add(position), mode: workflowMode, lookThroughShot };
		setPrevious({ ...origin, id });
		if (lookThroughShot) exitShotLook();
		else setTlPlaying(false);
		const { points, mode } = route();
		if (mode) selectWorkflowMode(mode);
		const box = new Box3();
		for (const { x, y, z } of points) box.expandByPoint(new Vector3(x, y, z));
		const target = box.getCenter(new Vector3()), size = box.getSize(new Vector3());
		const aspect = editorAspect(view, mainPaneRef.current);
		const distance = Math.max(1.5, size.length() * 0.73 / (Math.tan(view.fov * Math.PI / 360) * Math.min(1, aspect)));
		const offset = size.x >= size.z ? new Vector3(0.15, 0.55, 1) : new Vector3(1, 0.55, 0.15);
		aimEditor(offset.setLength(distance).add(target), target);
	}
	return [focused, toggle];
}
