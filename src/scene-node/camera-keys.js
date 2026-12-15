import { useLayoutEffect, useMemo, useState } from "react";
import { SCENE_NODE } from "./mode.js";
import { RAIL_FOLLOW_MIN_FRAMES } from "../camera-rail-schedule.js";

const MIN_PITCH = 10;
const HIT_RADIUS = 6;

// The ruler ticks mark frame centres. Adjacent cuts meet midway between
// ticks, including at high zoom. Real gaps still take up their full duration.
export function shotStripStyle({ startPct, endPct }, displayFrameCount) {
	const half = 0.5 / Math.max(1, displayFrameCount - 1);
	return { "--tl-f-start": Math.max(0, startPct - half), "--tl-f-end": Math.min(1, endPct + half) };
}

// Keep the two end diamonds inside the card. Only compress the ends of
// the strip so interior keys stay under their actual ruler ticks.
function markerX(x, start, end) {
	const inset = Math.min(9, (end - start) / 4);
	if (x - start < inset * 2) return start + inset + (x - start) / 2;
	if (end - x < inset * 2) return end - inset - (end - x) / 2;
	return x;
}

// In a dense run, a fine line joins the ticks. Each key keeps its own
// pointer target, meeting neighbouring targets halfway between centres.
export function layoutCameraKeys(shot, pitch) {
	// The rail editor owns this row. Its source keys return if the rail is removed.
	if (shot.camera?.keyedRail && shot.camera.mode === "rail" && shot.camera.railFollow?.mode !== "off"
		&& shot.endFrame - shot.startFrame + 1 >= RAIL_FOLLOW_MIN_FRAMES) return [];
	const start = shot.startFrame * pitch;
	const end = shot.endFrame * pitch;
	const keys = [...(shot.cameraKeys ?? [])].sort((a, b) => a.frame - b.frame);
	// Snap hit boundaries to whole pixels. A fractional target narrower than
	// two pixels can otherwise hand its own centre to the following key.
	const xs = keys.map(key => Math.round(markerX(key.frame * pitch, start, end)));
	return keys.map((key, i) => {
		const x = xs[i];
		const prev = x - (xs[i - 1] ?? -Infinity);
		const next = (xs[i + 1] ?? Infinity) - x;
		const left = Math.floor(Math.min(HIT_RADIUS, prev / 2, Math.max(0, x - start)));
		const right = Math.ceil(Math.min(HIT_RADIUS, next / 2, Math.max(0, end - x)));
		// At less than one pixel per frame, never stack multiple click
		// targets on one pixel. Zooming in restores individual hit areas.
		const width = next === 0 ? left : Math.max(1, left + right);
		const style = { left: `${x - left}px`, width: `${width}px`, "--cam-offset": `${left}px` };
		if (prev >= MIN_PITCH && next < MIN_PITCH) {
			let last = i + 1;
			while (last + 1 < xs.length && xs[last + 1] - xs[last] < MIN_PITCH) last++;
			style["--cam-run"] = `${Math.max(3, xs[last] - x)}px`;
		}
		return { key, style, grouped: prev < MIN_PITCH || next < MIN_PITCH };
	});
}

// Leave room for the entire tabular number, even when the playhead
// reaches the very first or last pixel. Only hide ticks under the label.
export function frameReadout(frame, displayFrameCount, width) {
	if (!width) return null;
	const pitch = width / Math.max(1, displayFrameCount - 1);
	const digits = value => 7 * String(value).length;
	const radius = Math.min(width / 2, 7 + digits(frame) / 2);
	const left = Math.max(radius, Math.min(width - radius, frame * pitch));
	return {
		style: { left, width: radius * 2 },
		covers: tick => Math.abs(tick * pitch - left) < radius + digits(tick) / 2 + 3,
	};
}

export function useCameraMarkers(shots, displayFrameCount, rulerRef, expanded) {
	const [width, setWidth] = useState(0);
	useLayoutEffect(() => {
		const lane = rulerRef.current;
		if (!SCENE_NODE || !expanded || !lane) return;
		const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
		observer.observe(lane);
		return () => observer.disconnect();
	}, [expanded, rulerRef]);
	const cameraMarkers = useMemo(() => {
		const frames = Math.max(1, displayFrameCount - 1);
		return shots.map(shot => SCENE_NODE && width
			? layoutCameraKeys(shot, width / frames)
			: (shot.cameraKeys ?? []).map(key => ({ key, style: { "--tl-f": key.frame / frames } })));
	}, [shots, displayFrameCount, width]);
	return { cameraMarkers, rulerWidth: width };
}
