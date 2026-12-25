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

/** The stretches where the scene's code itself moves the body, each a box on the body's row. Pose keys go on top of them. */
export function BodyMotion({ lane: { motion, open, onToggle }, at, fps, onScrub }) {
	return motion.map(({ start, end }) => <span key={start} className="tl-body-clip" data-testid="scene-body-motion" style={{ "--tl-f": at(start), "--tl-f2": at(end) }}
		title={ko("Movement written in the scene's code. Pose keys change it from there. Double-click to pose.", "장면 코드에 들어 있는 움직임이에요. 포즈 키를 찍으면 이 위에 덧입혀져요. 두 번 누르면 포즈 편집이 열려요.", "场景代码中的动作，姿势关键帧会叠加其上。双击可编辑姿势。")}
		onPointerDown={event => { if (event.button === 0) onScrub(event); }} onDoubleClick={open ? undefined : onToggle}>
		<b>{ko("Motion", "모션", "动作")}</b><small><i>{start}–{end} · </i>{((end - start + 1) / fps).toFixed(1)}{ko("s", "초", "秒")}</small>
	</span>);
}
