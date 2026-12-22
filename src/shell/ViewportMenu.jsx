import { useEffect, useState } from "react";
import { useStudioShell } from "./studio-shell-context.js";
import { ko } from "../locale.js";
import RailIcon from "./RailIcon.jsx";

/** One open overlay menu at a time; outside pointerdown or Escape closes it. */
export function useOverlayMenu() {
	const [open, setOpen] = useState(null);
	useEffect(() => {
		if (!open) return undefined;
		const onPointerDown = (event) => {
			if (event.target instanceof Element && event.target.closest(`[data-vp-menu="${open}"]`)) return;
			setOpen(null);
		};
		const onKeyDown = (event) => {
			if (event.key !== "Escape") return;
			document.querySelector(`[data-vp-menu="${open}"] > button`)?.focus();
			setOpen(null);
		};
		// The stage can consume a press before it reaches the document.
		window.addEventListener("pointerdown", onPointerDown, true);
		window.addEventListener("keydown", onKeyDown);
		return () => {
			window.removeEventListener("pointerdown", onPointerDown, true);
			window.removeEventListener("keydown", onKeyDown);
		};
	}, [open]);
	return {
		open,
		close: () => setOpen(null),
		toggle: (id) => setOpen((current) => (current === id ? null : id)),
	};
}

export function MenuItem({ checked, role = "menuitemradio", className = "", children, ...props }) {
	return (
		<button type="button" role={role} aria-checked={checked} className={"vp-menu-item " + className} {...props}>
			<span className="vp-menu-mark" aria-hidden="true">{checked ? "✓" : ""}</span>
			{children}
		</button>
	);
}

export function ShadingMenu({ menu, resetAutoColor }) {
	const { autoColor, sketch, setSketch } = useStudioShell();
	const shadingLabel = ko("Shading", "셰이딩", "着色");
	const originalLabel = sketch ? ko("Original", "원본", "原始") : ko("Clay Lit", "클레이 조명");
	const sketchLabel = ko("Sketch", "스케치", "素描");
	function original() {
		if (sketch) setSketch({ ...sketch, enabled: false });
		else resetAutoColor();
		menu.close();
	}
	return (
		<div className="vp-menu-wrap" data-vp-menu="shading">
			<button type="button" className="vp-pill-segment" data-testid="shading-trigger"
				aria-haspopup="menu" aria-expanded={menu.open === "shading"} aria-label={shadingLabel}
				title={shadingLabel} onClick={() => menu.toggle("shading")}>
				<RailIcon name={sketch?.enabled ? "refine" : "shading"} />
				<span className="vp-label">{sketch?.enabled ? sketchLabel : originalLabel}</span>
			</button>
			{menu.open === "shading" && (
				<div className="vp-menu" role="menu" aria-label={shadingLabel}>
					<MenuItem checked={sketch ? !sketch.enabled : !autoColor} onClick={original}>
						{originalLabel}
					</MenuItem>
					{sketch && (
						<MenuItem checked={sketch.enabled} data-testid="shading-sketch" onClick={() => setSketch({ ...sketch, enabled: true })}>
							{sketchLabel}
						</MenuItem>
					)}
					{sketch?.enabled && (
						<div className="sketch-settings">
							<label className="sketch-width">
								{ko("Line width", "선 굵기", "线宽")}
								<input type="range" min=".5" max="2.5" step=".1" value={sketch.width}
									onDoubleClick={() => setSketch({ ...sketch, width: 1 })}
									onChange={e => setSketch({ ...sketch, width: e.target.valueAsNumber })} />
							</label>
							<label className="sketch-paint">
								{ko("Color fill", "채색", "上色")}
								<input type="range" min="0" max="1" step=".01" value={sketch.paint}
									onDoubleClick={() => setSketch({ ...sketch, paint: 0 })}
									onChange={e => setSketch({ ...sketch, paint: e.target.valueAsNumber })} />
							</label>
						</div>
					)}
				</div>
			)}
		</div>
	);
}
