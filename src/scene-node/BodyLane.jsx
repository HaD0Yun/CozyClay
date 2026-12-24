import { ko } from "../locale.js";
import ToolLabel from "./ToolLabel.jsx";

/** The name of the lane for posing by hand. Folded it only shows where the keys are; open, the handles are on the body. */
export function BodyLane({ lane }) {
	const { open, onToggle, bodies, id, onPick } = lane;
	return <span className="tl-track-label-stack">
		<span className="tl-track-subrow">
			<button type="button" className="tl-track-chip body scene-lane-toggle" data-lane-label="IK" data-testid="scene-body-toggle" aria-expanded={open} onClick={onToggle}
				title={open ? ko("Stop posing", "포즈 편집 닫기", "结束姿势编辑") : ko("Pose the body by its joints", "관절을 잡아 포즈 잡기", "通过关节调整姿势")}>
				<ToolLabel icon="chevron" />
				IK
			</button>
			{bodies.length > 1 ? <select className="tl-body-name" value={id ?? ""} data-testid="scene-body-pick" aria-label={ko("Body to pose", "포즈를 잡을 몸", "要调整姿势的身体")} onChange={event => onPick(event.target.value)}>
				{bodies.map(body => <option key={body.id} value={body.id}>{body.name}</option>)}
			</select> : <span className="tl-body-name">{bodies[0].name}</span>}
		</span>
		{open && <span className="tl-track-subrow indent"><span className="tl-track-chip ik" data-lane-label="IK keys">{ko("Keys", "키", "关键帧")}</span></span>}
	</span>;
}
