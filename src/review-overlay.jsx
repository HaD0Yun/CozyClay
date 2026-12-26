import { useEffect } from "react";
import { toggleViewportTool, useViewportTools } from "./viewport-tools.js";
import { PENCIL_COLORS, setPencilColor, usePencilColor } from "./scene-node/pencil-store.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import { ko } from "./locale.js";

export default function ReviewOverlay() {
	const { annotate } = useViewportTools();
	const { pencil, runStudioAction } = useStudioShell(), color = usePencilColor();
	useEffect(() => {
		if (!annotate) return undefined;
		const onKey = (event) => {
			if (event.target?.closest?.("input, textarea, select, [contenteditable]")) return;
			if (event.key !== "Escape") return;
			event.preventDefault();
			toggleViewportTool("annotate");
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, [annotate]);
	if (!annotate) return null;
	return (
		<div className="review-pencil-bar" data-testid="review-pencil-bar" role="toolbar" aria-label={ko("Pencil tools", "펜슬 도구")}>
			{PENCIL_COLORS.map((swatch, i) => <button key={swatch} type="button" className="review-pencil-swatch" aria-pressed={color === swatch} style={{ color: swatch }}
				aria-label={[ko("Yellow", "노랑", "黄色"), ko("Red", "빨강", "红色"), ko("Blue", "파랑", "蓝色")][i]} onClick={() => setPencilColor(swatch)} />)}
			<button type="button" disabled={!pencil.length} onClick={() => runStudioAction("pencil.undo")}>{ko("Undo", "되돌리기")}</button>
			<button type="button" disabled={!pencil.length} onClick={() => runStudioAction("pencil.clear")}>{ko("Clear", "지우기")}</button>
			<button type="button" onClick={() => toggleViewportTool("annotate")}>{ko("Done", "완료")}</button>
		</div>
	);
}
