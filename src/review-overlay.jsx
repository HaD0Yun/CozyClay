import { useEffect } from "react";
import { toggleViewportTool, useViewportTools } from "./viewport-tools.js";
import { clearPencilStrokes, PENCIL_COLORS, setPencilColor, undoPencilStroke, usePencilState } from "./scene-node/pencil-store.js";
import { ko } from "./locale.js";

export default function ReviewOverlay() {
	const { annotate } = useViewportTools();
	const { strokes, color } = usePencilState();
	useEffect(() => {
		if (!annotate) return undefined;
		const onKey = (event) => {
			if (event.target?.closest?.("input, textarea, select, [contenteditable]")) return;
			if (event.key === "Escape") {
				event.preventDefault();
				toggleViewportTool("annotate");
			} else if ((event.metaKey || event.ctrlKey) && !event.shiftKey && event.key.toLowerCase() === "z" && strokes.length) {
				event.preventDefault();
				event.stopImmediatePropagation();
				undoPencilStroke();
			}
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, [annotate, strokes.length]);
	if (!annotate) return null;
	return (
		<div className="review-pencil-bar" data-testid="review-pencil-bar" role="toolbar" aria-label={ko("Pencil tools", "펜슬 도구")}>
			{PENCIL_COLORS.map((swatch) => (
				<button key={swatch} type="button" className={"review-pencil-swatch" + (color === swatch ? " active" : "")}
					aria-label={swatch} aria-pressed={color === swatch} style={{ background: swatch }} onClick={() => setPencilColor(swatch)} />
			))}
			<span className="review-pencil-sep" aria-hidden="true" />
			<button type="button" className="review-pencil-btn" disabled={!strokes.length} onClick={undoPencilStroke}>{ko("Undo", "되돌리기")}</button>
			<button type="button" className="review-pencil-btn" disabled={!strokes.length} onClick={clearPencilStrokes}>{ko("Clear", "지우기")}</button>
			<button type="button" className="review-pencil-btn done" onClick={() => toggleViewportTool("annotate")}>{ko("Done", "완료")}</button>
		</div>
	);
}
