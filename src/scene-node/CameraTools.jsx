import { useEffect, useId, useRef, useState } from "react";
import { ko } from "../locale.js";
import ToolLabel from "./ToolLabel.jsx";
import { railSpeed, rideAtSpeed } from "../camera-rail-schedule.js";

const shown = speed => String(Number(speed.toFixed(speed < 1 ? 2 : 1)));

/** The whole ride's speed. The curve keeps its shape and the other shots their place: faster arrives earlier. */
export function ShotSpeed({ shot, railLength, fps, onChange }) {
	const [typed, setTyped] = useState(null);
	const frames = shot.endFrame - shot.startFrame + 1, speed = railSpeed(shot.camera, frames, railLength, fps);
	if (speed == null) return null;
	const apply = text => {
		const railFollow = Number(text) > 0 && Number(text) !== Number(shown(speed)) ? rideAtSpeed(shot.camera, frames, railLength, fps, Number(text)) : null;
		if (railFollow) onChange({ railFollow });
	};
	const commit = () => { if (typed !== null) apply(typed); setTyped(null); };
	return <label className="tl-shot-speed" title={ko("How fast the camera rides the whole rail. Faster arrives earlier and stays there; slower takes up to the whole shot.", "카메라가 레일 전체를 달리는 속도예요. 올리면 더 빨리 도착해서 멈춰 있고, 내리면 샷 끝까지 천천히 달려요.", "摄像机走完整条轨道的速度。调高会更早到达并停住，调低则最多用满整个镜头。")}>
		<span>{ko("Speed", "속도", "速度")}</span>
		<input type="number" min="0.1" max="50" step="0.1" data-testid="camera-rail-speed" value={typed ?? shown(speed)}
			onChange={event => {
				// The wheel and the arrow keys step it at once; a typed number waits until it is whole.
				if (event.nativeEvent.inputType) setTyped(event.currentTarget.value);
				else { setTyped(null); apply(event.currentTarget.value); }
			}}
			onKeyDown={event => { if (event.key === "Enter") commit(); if (event.key === "Escape") setTyped(null); }}
			onBlur={commit} />
		<small>m/s</small>
	</label>;
}

// Changing the reading affects every rail in the lane, including those
// outside the selected shot. It never selects a shot or moves the playhead.
export function CurveSwitch({ mode, onModeChange, hasCrane }) {
	const order = ["height", "speed"];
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
		const dismiss = () => panel.current?.hidePopover();
		window.addEventListener("resize", dismiss);
		return () => window.removeEventListener("resize", dismiss);
	}, []);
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
	if (!settings) return <>{children}{settings}</>;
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
