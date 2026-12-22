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
			{PENCIL_COLORS.map((swatch) => (
				<button key={swatch} type="button" className={"review-pencil-swatch" + (color === swatch ? " active" : "")}
					aria-label={swatch} aria-pressed={color === swatch} style={{ background: swatch }} onClick={() => setPencilColor(swatch)} />
			))}
			<span className="review-pencil-sep" aria-hidden="true" />
			<button type="button" className="review-pencil-btn" disabled={!pencil.length} onClick={() => runStudioAction("pencil.undo")}>{ko("Undo", "되돌리기")}</button>
			<button type="button" className="review-pencil-btn" disabled={!pencil.length} onClick={() => runStudioAction("pencil.clear")}>{ko("Clear", "지우기")}</button>
			<button type="button" className="review-pencil-btn done" onClick={() => toggleViewportTool("annotate")}>{ko("Done", "완료")}</button>
		</div>
	);
}
