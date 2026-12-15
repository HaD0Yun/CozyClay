import { useMemo } from "react";
import { ko } from "../locale.js";
import { duplicateShotStart } from "../cuts.js";
import { SCENE_NODE } from "../scene-node/mode.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";

// In the scene editor, selection puts the tools next to the selected
// shot's name. Scrubbing and trimming never put Delete under the pointer.
export default function ShotActions({ shot, shots, frame, frameCount, handlers }) {
	const noRoom = useMemo(() => SCENE_NODE && duplicateShotStart(shots, shot, frameCount) === undefined, [shots, shot, frameCount]);
	const invoke = (event, action) => {
		event.stopPropagation();
		action?.(shot.id);
	};
	return (
		<span className={SCENE_NODE ? "scene-shot-actions" : "tl-shot-actions"}>
			{SCENE_NODE ? <b title={shot.name}>{shot.name}</b> : (
				<button type="button" title={ko("Split at the playhead", "재생 헤드에서 분할")}
					disabled={frame <= shot.startFrame || frame > shot.endFrame}
					onClick={(e) => invoke(e, handlers.current.onShotSplit)}>
					{ko("Split", "분할")}
				</button>
			)}
			<button type="button" disabled={noRoom}
				title={noRoom ? ko("No free interval fits this shot", "이 샷이 들어갈 빈 구간이 없어요", "没有可容纳此镜头的空白区间") : ko("Duplicate shot", "샷 복제")}
				onClick={(e) => invoke(e, handlers.current.onShotDuplicate)}>
				<ToolLabel icon="copy">{ko("Duplicate", "복제")}</ToolLabel>
			</button>
			<button type="button" data-fid="shot_delete"
				title={ko("Delete shot and leave free-camera time", "샷을 지우고 자유 카메라 구간으로 비우기")}
				onClick={(e) => invoke(e, handlers.current.onShotRemove)}>
				<ToolLabel icon="remove">{ko("Delete", "삭제")}</ToolLabel>
			</button>
		</span>
	);
}
