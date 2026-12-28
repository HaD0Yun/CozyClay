import { railFromKeys } from "../keyed-rail.js";
import { ko } from "../locale.js";
import { useStudioShell } from "../shell/studio-shell-context.js";
import { useRouteView } from "./use-route-view.js";
import ToolLabel from "./ToolLabel.jsx";

export default function RailFocus({ shot }) {
	const { runStudioAction } = useStudioShell();
	const [focused, toggle] = useRouteView(shot?.id);
	const camera = shot?.camera;
	if (!camera) return null;
	const existing = camera.mode === "rail" && camera.cameraRail;
	const patch = !existing && camera.mode === "keys" && !camera.cameraRail && !shot.subjectIds?.length && railFromKeys(shot);
	if (!existing && !patch) return null;
	const edit = () => toggle(() => {
		if (patch) runStudioAction("shot.setCamera", { shotId: shot.id, patch: { ...patch, railFollow: null } });
		const { cameraRail, craneHeight } = patch || camera;
		const heights = craneHeight?.points.map(p => p.height) ?? [camera.followCam.height];
		return { mode: "camera", points: cameraRail.flatMap(({ x, z }) => [Math.min(...heights), Math.max(...heights)].map(y => ({ x, y, z }))) };
	});
	return <button type="button" className="btn full scene-edit-rail" data-testid="scene-edit-rail" aria-pressed={focused} onClick={edit}>
		{focused ? <><ToolLabel icon="back" />{ko("Back to scene", "장면으로", "返回场景")}</>
			: <><ToolLabel icon="path" />{ko("Edit rail", "레일 편집", "编辑轨道")}</>}
	</button>;
}
