import { useEffect, useId, useRef, useState } from "react";
import { ko } from "../locale.js";
import { SCENE_NODE } from "./mode.js";
import ToolLabel from "./ToolLabel.jsx";

// Changing the reading affects every rail in the lane, including those
// outside the selected shot. It never selects a shot or moves the playhead.
export function CurveSwitch({ mode, onModeChange, hasCrane }) {
	const order = SCENE_NODE ? ["height", "speed"] : ["speed", "height"];
	return (
		<span className="cam-mode-switch" role="group" aria-label={ko("Shot curve", "샷 곡선")}>
			{order.map(axis => (
				<button type="button" key={axis} className={"tl-camera-tool" + (mode === axis ? " active" : "")}
					aria-pressed={mode === axis} disabled={axis === "height" && !hasCrane}
					title={axis === "height" ? ko("Edit rail height", "레일 높이 편집", "编辑轨道高度") : ko("Edit camera speed", "카메라 속도 편집", "编辑摄影机速度")}
					onClick={() => onModeChange?.(axis)}>
					{axis === "height" ? ko("Height", "높이", "高度") : ko("Speed", "속도", "速度")}
				</button>
			))}
		</span>
	);
}

// The native popover sits above the dock's clipping and scroll containers.
// Measure when opened so the anchor follows the current dock size.
export function ShotOptions({ className, actions, children }) {
	const id = useId();
	const panel = useRef(null);
	useEffect(() => {
		if (!SCENE_NODE) return;
		const dismiss = () => panel.current?.hidePopover();
		window.addEventListener("resize", dismiss);
		return () => window.removeEventListener("resize", dismiss);
	}, []);
	if (!SCENE_NODE) return <details className={className}>
		<summary>{ko("Advanced", "고급")}</summary>{children}
	</details>;
	const name = ko("Shot settings", "샷 설정", "镜头设置");
	function place(event) {
		const button = event.currentTarget;
		const { right, bottom } = button.getBoundingClientRect();
		// In the stacked layout the tabs sit above the transport.
		const top = button.closest(".v2-dock").getBoundingClientRect().top;
		const style = panel.current.style;
		style.right = Math.max(8, window.innerWidth - Math.max(240, right)) + "px";
		const above = top > window.innerHeight / 2;
		style.bottom = above ? window.innerHeight - top + 6 + "px" : "auto";
		style.top = above ? "auto" : bottom + 6 + "px";
		style.maxHeight = (above ? top - 14 : window.innerHeight - bottom - 14) + "px";
	}
	return <>
		<button type="button" className="tl-camera-tool scene-shot-options" title={name}
			data-testid="scene-shot-options" popoverTarget={id} onClick={place}>
			<ToolLabel icon="settings">{name}</ToolLabel>
		</button>
		<div id={id} ref={panel} className={className} popover="auto" role="group" aria-label={name}>
			<div className="scene-shot-settings">
				{actions}
				{children}
			</div>
		</div>
	</>;
}

export function RecordingTools({ children, settings }) {
	const [open, setOpen] = useState(false);
	if (!SCENE_NODE || !settings) return <>{children}{settings}</>;
	const label = ko("Recording settings", "녹화 설정", "录制设置");
	return <>
		<div className="scene-camera-record">
			{children}
			<button type="button" className="btn" data-testid="scene-record-settings" title={label}
				aria-expanded={open} onClick={() => setOpen(value => !value)}>
				<ToolLabel icon="settings">{label}</ToolLabel>
			</button>
		</div>
		{open && settings}
	</>;
}
