import { ko } from "../locale.js";
import { isImeComposing } from "../ime.js";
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
			{(mode !== "keys") && <ToolLabel icon={mode === "rail" ? "path" : "focus"} />}
			<b>{<span>{shot.name}</span>}</b>
			{<span className="cut-number" aria-hidden="true">{String(index + 1).padStart(2, "0")}</span>}
			<small><i>{shot.startFrame}–{shot.endFrame} · </i>{duration}{ko("s", "초")}</small>
		</span>
	);
}
