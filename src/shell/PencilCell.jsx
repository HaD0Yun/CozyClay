import { FiEdit3 } from "react-icons/fi";
import { ko } from "../locale.js";
import { toggleViewportTool, useViewportTools } from "../viewport-tools.js";

export default function PencilCell() {
	const { annotate } = useViewportTools();
	return (
		<button
			type="button"
			className={"vp-tool-key vp-annotate-cell" + (annotate ? " active" : "")}
			data-testid="annotate"
			aria-pressed={annotate}
			aria-label={ko("Pencil", "펜슬")}
			title={ko("Pencil — draw on the frame; Esc leaves", "펜슬 — 현재 프레임 위에 직접 그리기; Esc로 나가기")}
			onClick={() => toggleViewportTool("annotate")}
		>
			<FiEdit3 className="vp-icon" size={13} aria-hidden="true" />
			<span className="vp-label">{ko("Pencil", "펜슬")}</span>
		</button>
	);
}
