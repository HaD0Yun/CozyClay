import { useEffect, useId, useRef, useState } from "react";
import { ko } from "../locale.js";
import ToolLabel from "./ToolLabel.jsx";
import { craneHeightAt } from "../camera-follow.js";
import { railSpeed, rideAtSpeed } from "../camera-rail-schedule.js";

/** A number beside its curve. The arrow keys and the wheel step it at once; a typed one waits until it is whole. */
export function LaneNumber({ value, digits, unit, min, max, title, testId, onChange }) {
	const [typed, setTyped] = useState(null);
	const shown = String(Number(value.toFixed(digits)));
	const apply = text => { const next = Number(text); if (text !== "" && Number.isFinite(next) && String(next) !== shown) onChange(Math.max(min, Math.min(max, next))); };
	const commit = () => { if (typed !== null) apply(typed); setTyped(null); };
	return <label className="tl-lane-number" title={title}>
		<input type="number" min={min} max={max} step="0.1" data-testid={testId} aria-label={title} value={typed ?? shown}
			onChange={event => {
				if (event.nativeEvent.inputType) setTyped(event.currentTarget.value);
				else { setTyped(null); apply(event.currentTarget.value); }
			}}
			onKeyDown={event => { if (event.key === "Enter") commit(); if (event.key === "Escape") setTyped(null); }}
			onBlur={commit} />
		<small>{unit}</small>
	</label>;
}

/** `of`: whose ride it is, the camera's when nothing is said. */
export function LaneRow({ lane, name, of, children }) {
	return <span className="tl-track-subrow indent tl-ride-row" data-ride-of={of}><span className="tl-track-chip crane" data-lane-label={lane}>{name}</span>{children}</span>;
}

/** The two rows under the cuts, each beside its own curve: how high the camera rides, and how fast. The numbers are those
 * of the shot under the playhead: a picked point's height, or the height here, which lifts the whole ride. */
export function RideRows({ shot, railLength, fps, progress, pointIndex, onChange, onPointDelete, onSpeedReset }) {
	const points = shot?.camera?.craneHeight?.points, picked = points?.[pointIndex];
	const height = picked?.height ?? (points && craneHeightAt({ points }, Math.max(0, Math.min(1, progress ?? 0))));
	const frames = shot ? shot.endFrame - shot.startFrame + 1 : 0, speed = shot && railLength ? railSpeed(shot.camera, frames, railLength, fps) : null;
	return <>
		<LaneRow lane="Height" name={ko("Height", "높이", "高度")}>
			{points && picked && pointIndex > 0 && pointIndex < points.length - 1 && <button type="button" className="tl-lane-action" data-testid="camera-point-remove" onClick={onPointDelete}
				title={ko("Remove this point", "이 점 삭제", "删除此点")}><ToolLabel icon="minus">{ko("Remove this point", "이 점 삭제", "删除此点")}</ToolLabel></button>}
			{points && <LaneNumber value={height} digits={2} unit="m" min={0.1} max={12} testId="camera-rail-height"
				title={picked ? ko("Height of this point", "이 점의 높이", "此点的高度") : ko("Camera height here; changing it lifts the whole ride", "지금 카메라 높이. 바꾸면 레일 전체가 함께 올라가요", "此处的摄像机高度；更改会抬升整段移动")}
				onChange={next => onChange({ craneHeight: { points: points.map((point, index) => picked
					? index === pointIndex ? { ...point, height: next } : point : { ...point, height: Math.max(0.1, Math.min(12, point.height + next - height)) }) } })} />}
		</LaneRow>
		<LaneRow lane="Speed" name={ko("Speed", "속도", "速度")}>
			{onSpeedReset && <button type="button" className="tl-lane-action" data-testid="camera-speed-reset" onClick={onSpeedReset}
				title={ko("Back to constant speed", "등속으로 되돌리기", "恢复匀速")}><ToolLabel icon="reset">{ko("Back to constant speed", "등속으로 되돌리기", "恢复匀速")}</ToolLabel></button>}
			{speed != null && <LaneNumber value={speed} digits={speed < 1 ? 2 : 1} unit="m/s" min={0.1} max={50} testId="camera-rail-speed"
				title={ko("How fast the camera rides the whole rail. Faster arrives earlier and stays there; slower takes up to the whole shot.", "카메라가 레일 전체를 달리는 속도예요. 올리면 더 빨리 도착해서 멈춰 있고, 내리면 샷 끝까지 천천히 달려요.", "摄像机走完整条轨道的速度。调高会更早到达并停住，调低则最多用满整个镜头。")}
				onChange={next => { const railFollow = rideAtSpeed(shot.camera, frames, railLength, fps, next); if (railFollow) onChange({ railFollow }); }} />}
		</LaneRow>
	</>;
}

// The native popover sits above the dock's clipping and scroll containers.
// Measure when opened so the anchor follows the current dock size.
export function ShotOptions({ className, actions, children, name = ko("Shot settings", "샷 설정", "镜头设置"), testId = "scene-shot-options" }) {
	const id = useId();
	const panel = useRef(null);
	useEffect(() => {
		const dismiss = () => panel.current?.hidePopover();
		window.addEventListener("resize", dismiss);
		return () => window.removeEventListener("resize", dismiss);
	}, []);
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
			data-testid={testId} popoverTarget={id} onClick={place}>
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
