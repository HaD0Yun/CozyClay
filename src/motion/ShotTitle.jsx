import { ko } from "../locale.js";
import { isImeComposing } from "../ime.js";
import { SCENE_NODE } from "../scene-node/mode.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";

export default function ShotTitle({ shot, index, duration, mode, renaming, onFinish }) {
	if (renaming) {
		return (
			<input
				className="tl-shot-name-input"
				defaultValue={shot.name}
				autoFocus
				onClick={(e) => e.stopPropagation()}
				onBlur={(e) => onFinish(e.target.value)}
				onKeyDown={(e) => {
					if (isImeComposing(e)) return;
					if (e.key === "Enter") e.currentTarget.blur();
					if (e.key === "Escape") onFinish("");
				}}
			/>
		);
	}
	return (
		<span className="tl-shot-label">
			{SCENE_NODE && mode !== "keys" && <ToolLabel icon={mode === "rail" ? "path" : "focus"} />}
			<b>{SCENE_NODE ? <span>{shot.name}</span> : shot.name}</b>
			{SCENE_NODE && <span className="cut-number" aria-hidden="true">{String(index + 1).padStart(2, "0")}</span>}
			<small>{!SCENE_NODE && `${shot.startFrame}–${shot.endFrame} · `}{duration}{ko("s", "초")}</small>
		</span>
	);
}
