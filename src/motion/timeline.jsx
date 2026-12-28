import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { frameFromClientX, groupKeyRuns, KEY_RUN_MIN, shotBlockGeometry } from "./timeline-coordinates.js";
import { useTimelineKeys } from "./use-timeline-keys.js"; import { beginEdgeDrag, edgeDragFrame } from "./shot-edge-drag.js";
import { createPlaybackClock } from "./playback-clock.js";
import { startPlaybackRun } from "../playback-telemetry.js";

import { ko } from "../locale.js";
import ShotTitle from "./ShotTitle.jsx";
import { buildRail, craneHeightAt } from "../camera-follow.js"; import { useLiveDrag } from "./live-drag.js";
import { RAIL_FOLLOW_MIN_FRAMES, railSpeed } from "../camera-rail-schedule.js";
import { flatTiming, timingIsFlat, envelopeDrag, insertCut, removeCut, segmentAt, CUT_MIN_GAP } from "../speed-envelope.js";
import { NotePinButton, NotePins } from "./TimelineNotePins.jsx"; import { ikLanePress } from "./pose-key-door.js"; import { railShownPitchDeg } from "../camera-rail-head.js"; import { craneClickRefusal, hintBeside } from "../control-hints.js";
import { ShotFilmstrip, useFilmstrip } from "../scene-node/ShotFilmstrip.jsx";
import { frameReadout, shotStripStyle, useCameraMarkers } from "../scene-node/camera-keys.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";
import { RideRows, ShotOptions } from "../scene-node/CameraTools.jsx";
import { ObjectPathTools, ObjectRideRows } from "../scene-node/ObjectPathTools.jsx";
import { BodyLane, BodyTrack } from "../scene-node/BodyLane.jsx";
import ShotActions from "./ShotActions.jsx";
import "./timeline.css";

/**
 * A cut contains the keys for its own camera. A key can be selected,
 * dragged in time or removed. The body track appears for manual pose edits.
 */

const DEFAULT_FRAME_COUNT = 360; // 15 s @ 24 fps, the production clock the app timeline runs on
const DEFAULT_FPS = 24;
// Trackpad/wheel zoom over the FRAME ruler: the gesture changes only the
// horizontal visual scale of the time surface — never frameCount, fps,
// or shot duration.
const ZOOM_MIN = 1 / 3; // show up to 3× more frames than the 1× viewport
const ZOOM_DEFAULT = 1;
const ZOOM_MAX = 8;
const ZOOM_STEP = 0.25; // one wheel notch = one zoom step
// Wheel deltas are accumulated in pixels; LINE/PAGE deltas are normalized
// (a line-mode notch is ~3 lines). A step fires every 50 px, capped at 3
// steps per event so a violent flick cannot jump the whole range.
const WHEEL_STEP_PX = 50;
const MAX_WHEEL_STEPS = 3;

/** IK keys live on the Full-Body lane: one marker per keyed frame, holding
 * a sparse set of the limbs the user has moved (never every joint). */
const IK_LANE = "Full-Body";
const SHOTS_LANE = "Shots";
const TRACKS = [IK_LANE, SHOTS_LANE];
// Ruler labels and lane gridlines share one 10-frame cadence, so authored
// elements (camera and IK keys) always land on visible
// lines. Label density adapts to zoom in 10-based steps.
const GRID_STEP_FRAMES = 10;
const LABEL_STEPS = [10, 20, 50, 100, 200, 500, 1000];
const MAX_LABELS = 30;

const framePct = (f, count) => (count > 1 ? f / (count - 1) : 0);

// Timeline frames are addressed from zero, while the clip duration is the
// number of frames divided by its clock. Keeping this conversion local makes
// the readout honest at any loaded fps (the final frame is just shy of the
// displayed total duration, as it is in an actual frame sequence).
const CAMERA_BLOCK_DEFAULTS = {
	distance: 3,
	height: 1.6,
	response: 0.7,
	lead: 0.25,
	railStartMode: "head",
	pitchOffsetDeg: 0,
	orbitOffsetDeg: 0,
};
function cameraBlockMode(shot) {
	const mode = shot?.camera?.mode;
	if (mode === "keys" || mode === "follow" || mode === "rail") return mode;
	if (shot?.camera?.cameraRail) return "rail";
	if (shot?.camera?.followCam?.enabled) return "follow";
	return "keys";
}

function cameraBlockFollow(shot) {
	return { ...CAMERA_BLOCK_DEFAULTS, ...(shot?.camera?.followCam ?? {}) };
}

function signedDegrees(value) {
	const rounded = Math.round(Number(value) || 0);
	return `${rounded >= 0 ? "+" : ""}${rounded}\u00b0`;
}

function signedValue(value) {
	const rounded = Math.round((Number(value) || 0) * 10) / 10;
	return `${rounded >= 0 ? "+" : ""}${rounded}`;
}

/**
 * The crane's path between its points, sampled from the model that flies the
 * camera. craneHeightAt() runs a monotone cubic, so straight segments drew a
 * motion the rig never performs — an eased rise read as a mechanical ramp, and
 * a point dragged past its neighbours showed no overshoot where the real lens
 * has none either. Sampling keeps the picture honest without a second
 * implementation of the easing.
 */
function craneCurvePath(points, xFor, yFor, heightAt) {
	const crane = { points };
	const steps = Math.max(24, points.length * 12);
	let d = `M ${xFor(points[0].t)} ${yFor(points[0].height)}`;
	for (let step = 1; step <= steps; step += 1) {
		const t = points[0].t + (points[points.length - 1].t - points[0].t) * (step / steps);
		d += ` L ${xFor(t)} ${yFor(heightAt ? heightAt(t) : craneHeightAt(crane, t))}`;
	}
	return d;
}

/**
 * The crane's height curve, drawn as a real graph: time across the take's own
 * window, metres up. It is the twin of the speed graph rather than a strip of
 * dots — same zero line, same fill, same readout — because a height profile is
 * read the same way a speed profile is, and two instruments that answer
 * different questions should still be read with one pair of eyes.
 *
 * Every gesture lands on the graph itself: press near a point to take it,
 * press anywhere else to add one there, drag to set the height. The points are
 * generous circles, not pixel dots, so a lens height is aimed at with the
 * wrist rather than with the fingertip.
 */
function CraneHeightEditor(props) { return props.crane?.points?.length && props.railRange ? <CraneHeightGraph {...props} /> : null; }
function CraneHeightGraph({ crane, railRange, durationFrames, selectedIndex, onSelect, onAddPoint, onChangePoints, onDragGiveUp, least = 0.1, heightAt = null }) {
	const svgRef = useRef(null);
	const dragRef = useRef(null);
	const [draftPoints, setDraftPoints] = useState(null);
	// The axis is frozen for the whole gesture. A scale that grew with the draft
	// would re-map the pointer under itself on every move — one flick of the
	// wrist and the value runs away by tens of metres.
	const [held, setHeld] = useState(null); // { index, scale }
	const points = draftPoints ?? crane.points;
	const origin = railRange.start / Math.max(1, durationFrames - 1);
	const span = Math.max(0.001, (railRange.end - railRange.start) / Math.max(1, durationFrames - 1));
	const maxHeight = held?.scale ?? Math.max(4, Math.ceil(Math.max(...crane.points.map((point) => point.height), 1) * 1.25));
	const xFor = (t) => origin + t * span;
	const yFor = (height) => 0.9 - (Math.max(least, Math.min(maxHeight, height)) - least) / Math.max(0.1, maxHeight - least) * 0.78;
	const locate = (event) => {
		const rect = svgRef.current?.getBoundingClientRect();
		if (!rect || rect.width < 2 || rect.height < 2) return null;
		const takeX = (event.clientX - rect.left) / rect.width;
		const graphY = (event.clientY - rect.top) / rect.height;
		const t = Math.max(0, Math.min(1, (takeX - origin) / span));
		const height = least + (0.9 - graphY) / 0.78 * (maxHeight - least);
		return { takeX, graphY, t, height: Math.max(least, Math.min(maxHeight, height)) };
	};
	const dropDrag = () => { dragRef.current = null; setDraftPoints(null); setHeld(null); };
	const live = useLiveDrag(held !== null, { send: (next) => onChangePoints?.(next), giveUp: () => onDragGiveUp?.(), drop: dropDrag });
	const finishDrag = (event) => {
		const drag = dragRef.current;
		if (!drag) return;
		event.preventDefault();
		event.stopPropagation();
		// Back where it was taken, or taken away by the system: as if it had never been touched.
		if (event.type === "pointercancel" || (drag.moved && drag.points?.[drag.index].height === drag.start.value)) live.stop();
		else if (drag.moved) live.flush();
		else if (drag.addAt != null) onAddPoint?.(drag.addAt);
		dropDrag();
		event.currentTarget.releasePointerCapture?.(event.pointerId);
	};
	const onPointerDown = (event) => {
		if (event.button !== 0) return;
		const at = locate(event);
		if (!at) return;
		// a dozen pixels either way takes the point; anywhere else on the line is room for a new one
		const reach = Math.min(0.12, 12 / Math.max(1, svgRef.current.getBoundingClientRect().width * span));
		const nearest = points.reduce((best, point, index) => {
			const distance = Math.abs(point.t - at.t);
			return distance < best.distance ? { index, distance } : best;
		}, { index: -1, distance: reach });
		event.preventDefault();
		event.stopPropagation();
		if (nearest.index >= 0) {
			onSelect?.(nearest.index);
			dragRef.current = {
				index: nearest.index,
				points,
				moved: false,
				start: { clientY: event.clientY, value: points[nearest.index].height },
			};
			setHeld({ index: nearest.index, scale: maxHeight });
			svgRef.current?.setPointerCapture?.(event.pointerId);
			return;
		}
		if (at.t > 0.01 && at.t < 0.99) dragRef.current = { index: -1, points: null, moved: false, addAt: at.t, start: { clientY: event.clientY, value: at.height } };
	};
	const onPointerMove = (event) => {
		const drag = dragRef.current;
		if (!drag) return;
		event.preventDefault();
		event.stopPropagation();
		const at = locate(event);
		if (!at) return;
		if (drag.index < 0) {
			// A press on empty time becomes an add, not a drag — but only once the
			// hand has actually travelled, so a click is still a click.
			if (Math.abs(event.clientY - (drag.start?.clientY ?? event.clientY)) > 3) dragRef.current = { ...drag, moved: true };
			return;
		}
		// Metres per pixel, not "wherever the cursor is": the box is 39 px tall,
		// so following the pointer made every twitch a metre.
		const height = Math.max(least, Math.min(maxHeight, dragValue(drag.start, event, maxHeight / DRAG_TRAVEL_PX)));
		const moved = drag.moved || Math.abs(height - drag.start.value) > 0.005;
		const next = points.map((point, index) => index === drag.index ? { ...point, height } : point);
		dragRef.current = { ...drag, points: next, moved };
		setDraftPoints(next); if (moved) live.move(next);
	};
	useEffect(() => {
		const move = (event) => onPointerMove(event);
		const up = (event) => finishDrag(event);
		window.addEventListener("pointermove", move, true);
		window.addEventListener("pointerup", up, true);
		window.addEventListener("pointercancel", up, true);
		return () => {
			window.removeEventListener("pointermove", move, true);
			window.removeEventListener("pointerup", up, true);
			window.removeEventListener("pointercancel", up, true);
		};
	}, [points, origin, span, maxHeight]);
	const topLabel = maxHeight.toFixed(1);
	const midLabel = (maxHeight / 2).toFixed(1);
	return (
		<div className="tl-crane-editor" title={ko("Crane height: click to add, click a point to select, drag vertically to change height", "크레인 높이: 클릭해 추가하고, 점을 눌러 선택하고, 위아래로 끌어 높이를 바꿉니다")}>
			<svg
				ref={svgRef}
				className="tl-crane-editor-svg"
				viewBox="0 0 1 1"
				preserveAspectRatio="none"
				onPointerDown={onPointerDown}
				onPointerMove={onPointerMove}
				onPointerUp={finishDrag}
				onPointerCancel={finishDrag}
				onDoubleClick={(event) => event.stopPropagation()}
			>
				<rect className="tl-crane-editor-hit" x="0" y="0" width="1" height="1" />
				{origin > 0.001 && <rect className="sg-outside" x="0" y="0" width={origin} height="1" />}
				{origin + span < 0.999 && <rect className="sg-outside" x={origin + span} y="0" width={1 - origin - span} height="1" />}
				<line className="tl-crane-grid" x1={origin} y1={yFor(maxHeight / 2)} x2={origin + span} y2={yFor(maxHeight / 2)} />
				<line className="sg-axis" x1="0" y1=".9" x2="1" y2=".9" />
				<path
					className="tl-crane-fill"
					d={`${craneCurvePath(points, xFor, yFor, draftPoints ? null : heightAt)} L ${xFor(1)} 0.9 L ${xFor(0)} 0.9 Z`}
				/>
				<path className="tl-crane-line" d={craneCurvePath(points, xFor, yFor, draftPoints ? null : heightAt)} />
				{points.map((point, index) => (
					<line
						key={index}
						className={"tl-crane-time-pick" + (index === selectedIndex ? " selected" : "")}
						x1={xFor(point.t)}
						y1={yFor(point.height)}
						x2={xFor(point.t)}
						y2=".9"
					/>
				))}
			</svg>
			{/* The dots are HTML, not SVG: the graph's viewBox is stretched to the
			    lane, which would squash a circle into a sliver and take its hit
			    area with it. */}
			{points.map((point, index) => (
				<button
					key={index}
					type="button"
					className={"tl-crane-knob" + (index === selectedIndex ? " selected" : "")}
					// an end point sits ON the window edge; clamp it inside so the knob stays whole. The clamp is the
					// knob's own radius: a wider one pinned every knob of a 20 px Shot strip to one row, off its curve.
					style={{ left: `clamp(5px, ${xFor(point.t) * 100}%, calc(100% - 5px))`, top: `clamp(5px, ${yFor(point.height) * 100}%, calc(100% - 5px))` }}
					aria-label={ko(`Crane point ${index + 1}, ${point.height.toFixed(1)} metres`, `크레인 점 ${index + 1}, ${point.height.toFixed(1)}미터`, `摇臂点 ${index + 1}，${point.height.toFixed(1)} 米`)}
					aria-pressed={index === selectedIndex}
					onClick={(event) => { if (event.detail === 0) onSelect?.(index); }}
					onPointerDown={(event) => {
						event.preventDefault();
						event.stopPropagation();
						onSelect?.(index);
						dragRef.current = { index, points, moved: false, start: { clientY: event.clientY, value: point.height } };
						setHeld({ index, scale: maxHeight });
						svgRef.current?.setPointerCapture?.(event.pointerId);
					}}
				/>
			))}
			<span className="sg-scale-top">{topLabel}</span>
			<span className="sg-scale-avg" style={{ top: `${yFor(maxHeight / 2) * 100}%` }}>{midLabel}</span>
			<span className="sg-scale-zero">0</span>
			{draftPoints && held && (
				<span className="sg-readout" style={{ left: `${xFor(points[held.index].t) * 100}%` }}>
					{points[held.index].height.toFixed(2)} m
				</span>
			)}
		</div>
	);
}

/** The y-axis follows the data — a display clamp would flatten a real curve
 * into a ceiling plateau and break the visible area, which is the whole
 * point of the editor. Floor at 2x average so a flat route keeps sane
 * proportions; headroom 15% so the peak never kisses the frame. */
const GRAPH_MIN_SCALE = 2;

/**
 * How far the hand travels to sweep a curve's whole range, in pixels.
 *
 * Mapping the pointer's position straight onto the value ties the sensitivity
 * to the surface's height — and a curve drawn inside a Shot box is 39 px tall,
 * so a two-pixel twitch swung the value across a quarter of its range. The
 * drag is a RATE instead: a fixed number of pixels per full sweep, so the same
 * wrist movement means the same change whether the curve is in a 39 px box or
 * an 88 px strip. Hold Shift for a quarter-speed pass over fine detail.
 */
const DRAG_TRAVEL_PX = 220;
const FINE_DRAG_FACTOR = 0.25;

function dragValue(start, event, unitsPerPx) {
	const gain = unitsPerPx * (event.shiftKey ? FINE_DRAG_FACTOR : 1);
	return start.value + (start.clientY - event.clientY) * gain;
}

const sgY = (value, yMax) => 1 - Math.min(value, yMax) / yMax;

/**
 * The speed editor, designed as its own instrument rather than a lane
 * decoration: a header carrying the facts (distance, time, average) and the
 * actions (cut, reset), and a body that reads like a graph — a zero line, a
 * dashed average line, an area-filled curve. Time across, speed up, and the
 * area under the curve is the distance: dragging a stretch up visibly sinks
 * the rest of its segment, because the arrival frame is not negotiable.
 *
 * Cuts are first-class: a header button pins the playhead's instant, a
 * double-click pins the pointer's, and each pin draws an amber diamond the
 * size of a handle — click to select, Delete to remove.
 */
function SpeedGraph({
	timing,
	windowStart = 0,
	windowFrac = 1,
	frame,
	frameCount,
	averageSpeed = 1,
	speedUnit = "m/s",
	onChange,
	onGestureStart,
	onGestureEnd,
	onDragGiveUp, // given for a shot's ride: its drag goes out live and can be given up (live-drag.js)
}) {
	const svgRef = useRef(null);
	const dragRef = useRef(null);
	const [selectedCut, setSelectedCut] = useState(null);
	const [readout, setReadout] = useState(null);
	const [draft, setDraft] = useState(null);
	const shown = draft ?? timing ?? flatTiming();
	const span = Math.max(1e-6, Math.min(1, windowFrac));
	const origin = Math.max(0, Math.min(1, windowStart));
	// While dragging, the axis may need to grow past the envelope's own peak;
	// it never shrinks mid-gesture (that would move the curve out from under
	// the pointer), and settles back to the data on release.
	const [dragPeak, setDragPeak] = useState(0);
	const envelopePeak = useMemo(() => Math.max(1, ...shown.envelopes.flat()), [shown]);
	const yMax = Math.max(GRAPH_MIN_SCALE, Math.ceil(Math.max(envelopePeak, dragPeak) * 1.15 * 2) / 2);

	const segments = useMemo(() => {
		const bounds = [{ t: 0, d: 0 }, ...shown.cuts, { t: 1, d: 1 }];
		return shown.envelopes.map((envelope, index) => {
			const a = bounds[index].t;
			const b = bounds[index + 1].t;
			const points = envelope.map((value, i) => {
				const x = origin + (a + (b - a) * (i / (envelope.length - 1))) * span;
				return `${x.toFixed(4)},${sgY(value, yMax).toFixed(4)}`;
			});
			return { key: index, a, b, line: points.join(" ") };
		});
	}, [shown, span, origin, yMax]);

	const locate = (event) => {
		const rect = svgRef.current?.getBoundingClientRect();
		if (!rect || rect.width < 2) return null;
		const takeX = (event.clientX - rect.left) / rect.width;
		const u = Math.min(1, Math.max(0, (takeX - origin) / span));
		const value = Math.max(0, (1 - (event.clientY - rect.top) / rect.height) * yMax);
		return { takeX, u, value };
	};

	/** The curve's own value at u, in multiples of the average. */
	const envelopeValueHere = (u) => {
		const bounds = [{ t: 0 }, ...shown.cuts, { t: 1 }];
		const index = segmentAt(shown.cuts, u);
		const a = bounds[index].t;
		const b = bounds[index + 1].t;
		const local = Math.max(0, Math.min(1, (u - a) / Math.max(1e-9, b - a)));
		const envelope = shown.envelopes[index];
		const position = local * (envelope.length - 1);
		const i = Math.min(envelope.length - 2, Math.floor(position));
		const fraction = position - i;
		return envelope[i] * (1 - fraction) + envelope[i + 1] * fraction;
	};

	const commit = (next, { gesture }) => {
		if (gesture) onGestureStart?.();
		onChange?.(next, { dragging: gesture });
		if (gesture) onGestureEnd?.();
	};

	const applyDrag = (at) => {
		const bounds = [{ t: 0 }, ...shown.cuts, { t: 1 }];
		const index = segmentAt(shown.cuts, at.u);
		const a = bounds[index].t;
		const b = bounds[index + 1].t;
		const local = (at.u - a) / Math.max(1e-9, b - a);
		const radius = Math.min(0.45, 0.1 / Math.max(0.05, b - a));
		const envelopes = shown.envelopes.map((envelope, i) => (i === index ? envelopeDrag(envelope, local, at.value, radius) : envelope));
		const next = { ...shown, envelopes };
		if (onDragGiveUp) { setDraft(next); live.move(next); } else onChange?.(next, { dragging: true });
		setDragPeak((peak) => Math.max(peak, at.value));
		setReadout({ x: at.takeX, value: at.value });
	};

	const onPointerDown = (event) => {
		if (event.button !== 0) return;
		const at = locate(event);
		if (!at || at.takeX > origin + span + 0.02 || at.takeX < origin - 0.02) return;
		event.preventDefault();
		try {
			event.currentTarget.setPointerCapture?.(event.pointerId);
		} catch {
			/* an unknown pointerId must not kill the press */
		}
		// The grab starts from the curve's OWN value here, so the first pixel of
		// travel nudges the line instead of teleporting it to the cursor.
		dragRef.current = { recorded: false, start: { clientY: event.clientY, value: envelopeValueHere(at.u) } };
		setSelectedCut(null);
	};
	const onPointerMove = (event) => {
		const drag = dragRef.current;
		if (!drag) return;
		const at = locate(event);
		if (!at) return;
		if (!drag.recorded) {
			drag.recorded = true;
			onGestureStart?.();
		}
		const value = Math.max(0, dragValue(drag.start, event, yMax / DRAG_TRAVEL_PX));
		applyDrag({ ...at, value });
	};
	const dropDrag = () => { dragRef.current = null; setReadout(null); setDragPeak(0); setDraft(null); };
	const live = useLiveDrag(draft !== null, { send: (next) => onChange?.(next, { dragging: true }), giveUp: () => onDragGiveUp?.(), drop: dropDrag });
	const onPointerUp = (event) => {
		const drag = dragRef.current;
		if (drag?.recorded && onDragGiveUp) { if (event.type === "pointercancel") live.stop(); else live.flush(); }
		dropDrag();
		if (drag?.recorded) onGestureEnd?.();
	};
	const addCutAt = (u) => {
		const next = insertCut(shown, u);
		if (next === shown || next === timing) return false;
		commit(next, { gesture: true });
		setSelectedCut(next.cuts.findIndex((cut) => Math.abs(cut.t - u) < CUT_MIN_GAP));
		return true;
	};
	const onDoubleClick = (event) => {
		const at = locate(event);
		if (!at) return;
		event.preventDefault();
		addCutAt(at.u);
	};

	const playheadTakeX = frameCount > 1 ? frame / (frameCount - 1) : 0;

	useEffect(() => {
		if (selectedCut == null) return undefined;
		const onKey = (event) => {
			if (event.key !== "Delete" && event.key !== "Backspace") return;
			if (document.activeElement && /INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) return;
			event.preventDefault();
			event.stopImmediatePropagation();
			const next = removeCut(shown, selectedCut);
			setSelectedCut(null);
			if (next !== shown) commit(next, { gesture: true });
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	});

	const avgY = sgY(1, yMax);
	return (
		<div className="sg sg-bare">
			<div className="sg-body" title={ko("Drag the curve · double-click or the button cuts · Delete removes a cut", "곡선을 끌어 조절 · 더블클릭이나 버튼으로 컷 · 컷 선택 후 Delete로 삭제")}>
				<svg
					ref={svgRef}
					viewBox="0 0 1 1"
					preserveAspectRatio="none"
					onPointerDown={onPointerDown}
					onPointerMove={onPointerMove}
					onPointerUp={onPointerUp}
					onPointerCancel={onPointerUp}
					onDoubleClick={onDoubleClick}
				>
					<defs>
						<linearGradient id="sg-fade" x1="0" y1="0" x2="0" y2="1">
							<stop offset="0%" stopOpacity="0.34" />
							<stop offset="100%" stopOpacity="0.05" />
						</linearGradient>
					</defs>
					<line className="sg-axis" x1="0" y1="1" x2="1" y2="1" />
					<line className="sg-average" x1={origin} y1={avgY} x2={origin + span} y2={avgY} />
					{origin > 0.001 && <rect className="sg-outside" x="0" y="0" width={origin} height="1" />}
					{origin + span < 0.999 && <rect className="sg-outside" x={origin + span} y="0" width={1 - origin - span} height="1" />}
					{segments.map((segment) => (
						<g key={segment.key}>
							<polygon
								className="sg-fill"
								fill="url(#sg-fade)"
								points={`${origin + segment.a * span},1 ${segment.line} ${origin + segment.b * span},1`}
							/>
							<polyline className="sg-line" points={segment.line} />
						</g>
					))}
					{shown.cuts.map((cut, index) => {
						const x = origin + cut.t * span;
						return (
							<g key={index} className={"sg-pin" + (index === selectedCut ? " selected" : "")}>
								<line className="sg-cut" x1={x} y1="0.06" x2={x} y2="1" />
								<line
									className="sg-cut-pick"
									x1={x}
									y1="0"
									x2={x}
									y2="1"
									onPointerDown={(event) => {
										event.stopPropagation();
										setSelectedCut(index === selectedCut ? null : index);
									}}
								/>
							</g>
						);
					})}
					<line className="sg-playhead" x1={playheadTakeX} y1="0" x2={playheadTakeX} y2="1" />
				</svg>
				{/* The pin heads are HTML, not SVG: the graph's 1×1 viewBox is
				    stretched to the lane, so a shape drawn inside it comes out as
				    wide as the lane is long, and a stroke on it swallowed the whole
				    graph. A positioned square keeps its size whatever the lane does. */}
				{shown.cuts.map((cut, index) => (
					<button
						key={index}
						type="button"
						className={"sg-cut-pin" + (index === selectedCut ? " selected" : "")}
						style={{ left: `${((origin + cut.t * span) * 100).toFixed(3)}%` }}
						aria-pressed={index === selectedCut}
						aria-label={ko("Cut", "컷")}
						title={ko("Cut: click to select, Delete removes it", "컷: 클릭해 선택, Delete로 삭제")}
						onPointerDown={(event) => {
							event.stopPropagation();
							event.preventDefault();
							setSelectedCut(index === selectedCut ? null : index);
						}}
					/>
				))}
				<span className="sg-scale-top">{Math.round(yMax * averageSpeed * 10) / 10}</span>
				<span className="sg-scale-avg" style={{ top: `${avgY * 100}%` }}>{averageSpeed.toFixed(1)}</span>
				<span className="sg-scale-zero">0</span>
				{readout && (
					<span className="sg-readout" style={{ left: `${readout.x * 100}%` }}>
						{(readout.value * averageSpeed).toFixed(1)} {speedUnit}
					</span>
				)}
			</div>
		</div>
	);
}

function CameraBlockEditor({
	shot, actions,
	previewing,
	railDraw,
	railLength,
	onChange,
	onPreview,
	onRailDrawToggle,
	onRailDelete,
}) {
	if (!shot) return null;
	const mode = cameraBlockMode(shot);
	const follow = cameraBlockFollow(shot);
	// The crane is always on for a rail (camera-block.js normalizes a stored
	// null to the flat profile), so a missing value only means "not rail yet".
	const crane = shot?.camera?.craneHeight
		?? (mode === "rail" && shot?.camera?.cameraRail
			? { points: [{ t: 0, height: follow.height }, { t: 1, height: follow.height }] }
			: null);
	const patchCamera = (patch) => onChange?.(patch);
	const patchFollow = (patch) => onChange?.({ followCam: { ...follow, ...patch } });
	const numberValue = (event) => Number(event.currentTarget.value);
	const metric = (value, places = 1) => Number(value).toFixed(places);
	const previewLabel = previewing ? ko("Stop", "정지") : ko("Preview", "미리보기");
	const drawLabel = railDraw ? ko("Drawing…", "그리는 중…") : railLength != null ? ko("Redraw rail", "레일 다시 그리기") : ko("Draw rail", "레일 그리기");
	return (
		<section className="tl-camera-editor" aria-label={ko(`Camera controls for ${shot.name}`, `${shot.name} 카메라 컨트롤`, `${shot.name} 的摄像机控制`)}>
			<strong className="tl-camera-editor-title">
				<span className="tl-subject-kind">{ko("CAMERA", "카메라")}</span>
				{shot.name}
			</strong>
			<button type="button" className={"tl-camera-tool" + (previewing ? " active" : "")} onClick={() => onPreview?.()}
				title={`${previewLabel} · ${shot.name}`}>
				<ToolLabel icon={previewing ? "stop" : "preview"}>{previewLabel}</ToolLabel>
			</button>
			<button type="button" data-testid={"sequencer-draw-rail"} className={"tl-camera-tool tl-rail-draw" + (railDraw ? " active" : "")}
				aria-pressed={railDraw} title={drawLabel} aria-label={drawLabel} onClick={() => onRailDrawToggle?.()}>
				<ToolLabel icon={railDraw ? "cancel" : "path"}>{railDraw ? drawLabel : ko("Draw rail", "레일 그리기")}</ToolLabel>
			</button>

			<label title={ko("Read automatically from the camera position", "현재 카메라 위치에서 자동으로 읽습니다")}>
				<span>{ko("Distance", "거리")}</span>
				<output className="tl-camera-metric">{metric(follow.distance, 2)}</output>
				<small>m</small>
			</label>
			{!(mode === "rail" && crane) && (
				<label title={ko("Read automatically from the camera position", "현재 카메라 위치에서 자동으로 읽습니다")}>
					<span>{ko("Height", "높이")}</span>
					<output className="tl-camera-metric">{metric(follow.height, 2)}</output>
					<small>m</small>
				</label>
			)}
			<label title={ko("Read automatically from the camera tilt", "현재 카메라 틸트에서 자동으로 읽습니다")}>
				<span>{ko("Pitch", "피치")}</span>
				<output className="tl-camera-metric">{signedValue(mode === "rail" ? railShownPitchDeg(shot.camera, follow.pitchOffsetDeg) : follow.pitchOffsetDeg)}</output>
				<small>°</small>
			</label>
			<ShotOptions key={shot.id} className="tl-camera-advanced" actions={actions}>
				{/* Rig behaviour you set once per shot and forget: it belongs where
				    the other set-once numbers already live, not in the row you
				    reach across every time you shape a curve. */}
				{railLength != null && (
					<button
						type="button"
						className="tl-camera-tool danger"
						title={shot.camera?.keyedRail ? ko("Restore the original camera keys", "원래 카메라 키 복원", "恢复原摄像机关键帧") : ko("Delete this Shot's rail geometry and return to Follow", "이 샷의 레일 경로를 삭제하고 팔로우로 돌아갑니다")}
						onClick={(event) => {
							event.currentTarget.closest("[popover]")?.hidePopover();
							onRailDelete?.();
						}}
					>
						{shot.camera?.keyedRail ? ko("Restore camera keys", "카메라 키 복원", "恢复摄像机关键帧") : ko("Delete rail", "레일 삭제")}
					</button>
				)}
				<button
					type="button"
					className={"tl-camera-tool" + (mode === "follow" ? " active" : "")}
					aria-pressed={mode === "follow"}
					title={ko("Keep the camera at the captured distance from the subject", "카메라와 피사체 사이의 현재 거리를 유지합니다")}
					onClick={() => patchCamera({ mode: mode === "follow" ? "keys" : "follow" })}
				>
					{mode === "follow" ? ko("Follow On", "따라가기 켜짐") : ko("Follow Off", "따라가기 꺼짐")}
				</button>
				<button
					type="button"
					className={"tl-camera-head" + (follow.railStartMode === "head" ? " active" : "")}
					aria-pressed={follow.railStartMode === "head"}
					title={ko("Choose whether the dolly starts at the rail head or the nearest useful point", "돌리가 레일 시작점 또는 가까운 지점에서 출발하도록 정합니다")}
					onClick={() => patchFollow({ railStartMode: follow.railStartMode === "head" ? "nearest" : "head" })}
				>
					{follow.railStartMode === "head" ? ko("Head start", "레일 처음부터") : ko("Nearest", "가까운 곳부터")}
				</button>
				<label title={ko("Set how softly the rig catches up", "카메라가 얼마나 부드럽게 따라붙는지 정합니다")}>
					<span>{ko("Damping", "부드러움")}</span>
					<input type="number" min="0.1" max="3" step="0.05" value={follow.response} onChange={(event) => patchFollow({ response: numberValue(event) })} />
					<small>s</small>
				</label>
				<label title={ko("Aim ahead of subject travel", "피사체 진행 방향을 미리 조준합니다")}>
					<span>{ko("Look-ahead", "앞서 보기")}</span>
					<input type="number" min="0" max="1" step="0.05" value={follow.lead} onChange={(event) => patchFollow({ lead: numberValue(event) })} />
					<small>s</small>
				</label>
			</ShotOptions>
			<span className="tl-camera-slate">
				{mode === "rail" ? `${ko("Dolly on rail", "레일 돌리")}${railLength == null ? "" : ` · ${railLength.toFixed(1)} m`}` : ko("Camera preview", "카메라 미리보기")}
			</span>
		</section>
	);
}

export default function Timeline({
	frame,
	frameCount = DEFAULT_FRAME_COUNT,
	fps = DEFAULT_FPS,
	playbackSpeed = 1,
	playing,
	workflowMode = "motion",
	ikMode = false,
	poseTools = null,
	ikFrames = [], // sorted full-body key frames
	shots = [],
	shotPreview = null,
	activeShotIdx = 0,
	selectedCameraBlockIdx,
	shotCutDisabled = false,
	onScrub,
	onAdvance,
	onStep,
	onPlayToggle,
	onIkKeyframeAdd,
	onIkKeyframeRemove,
	onIkKeyframeMove,
	onCameraMoveSelect,
	onCameraKeyframeAdd,
	onCameraKeyframeMove,
	onCameraKeyframeRemove,
	onCameraBlockSelect,
	onCameraBlockChange, onCameraDragGiveUp,
	onCameraPreview,
	railDraw = false,
	// The picked object and its path (use-object-ride.js): its curves stand where the camera's do.
	pathObject = null, cutsControl = null,
	craneSelectedIndex = null,
	// A camera bar over a prop or a character is ten controls for a thing you
	// are not editing; the bar belongs to the camera's own selection.
	cameraSelected = true,
	bodyLane = null,
	allowNotes = true,
	onCranePointAdd,
	onCranePointDelete,
	onCranePointSelect,
	cameraRailLength = null,
	onCameraRailDrawToggle,
	onCameraRailDelete,
	onShotSelect,
	onShotBoundaryMove,
	onShotRename,
	onShotRemove,
	onShotDuplicate,
	onShotCut,
	onShotSplit,
	onShotMove,
	
	// One undo entry per editing GESTURE. Fired once when a continuous drag
	// (or a keyboard nudge, or a text-editing session) begins, BEFORE the
	// first mutation lands, so App can snapshot the pre-gesture state exactly
	// once instead of once per pointermove tick.
	onEditGestureStart,
}) {
	const [expanded, setExpanded] = useState(true);
	const [zoom, setZoom] = useState(ZOOM_DEFAULT);
	
	const [renamingShotId, setRenamingShotId] = useState(null);
	const [movingShotId, setMovingShotId] = useState(null);
	const rulerRef = useRef(null);
	const bodyRef = useRef(null);
	const scrubbing = useRef(false);
	// Wheel zoom is driven by the pointer's live gesture: zoomRef tracks the
	// intended zoom synchronously between renders, renderedRef the zoom that
	// is actually in the DOM, and pendingScrollRef the scrollLeft to apply
	// right after the next render so the frame under the pointer stays put.
	const zoomRef = useRef(ZOOM_DEFAULT);
	const renderedRef = useRef(ZOOM_DEFAULT);
	const pendingScrollRef = useRef(null);
	// The window key/interval handlers register once; the latest callbacks
	// are read through a ref so they never go stale mid-playback.
	const handlers = useRef({});
	handlers.current = { onScrub, onAdvance, onStep, onPlayToggle, onIkKeyframeAdd, onIkKeyframeRemove, onIkKeyframeMove, onCameraMoveSelect, onCameraKeyframeAdd, onCameraKeyframeMove, onCameraKeyframeRemove, onCameraBlockSelect, onCameraBlockChange, onCameraPreview, onCameraRailDrawToggle, onCameraRailDelete, onShotSelect, onShotBoundaryMove, onShotRename, onShotRemove, onShotDuplicate, onShotCut, onShotSplit, onShotMove, onEditGestureStart };

	// Trackpad/wheel zoom over the FRAME ruler lane only. React registers
	// onWheel as passive, so a synthetic onWheel could never preventDefault —
	// attach a real non-passive listener instead, so a vertical gesture over
	// the ruler zooms the timeline instead of scrolling the page. Under Mac
	// natural scrolling the signed delta follows the physical gesture: two
	// fingers up (deltaY > 0) zooms IN, two fingers down (deltaY < 0) zooms
	// OUT. Horizontal swipes (deltaY === 0) are left alone so they scroll the
	// zoomed surface natively within .tl-body.
	useEffect(() => {
		const el = rulerRef.current;
		if (!el) return;
		let acc = 0;
		const onWheel = (e) => {
			if (e.deltaY === 0) return;
			e.preventDefault();
			const dy =
				e.deltaMode === 1 ? (e.deltaY * WHEEL_STEP_PX) / 3 : e.deltaMode === 2 ? e.deltaY * WHEEL_STEP_PX * 8 : e.deltaY;
			acc += dy;
			let steps = Math.trunc(acc / WHEEL_STEP_PX);
			steps = Math.max(-MAX_WHEEL_STEPS, Math.min(MAX_WHEEL_STEPS, steps));
			acc -= steps * WHEEL_STEP_PX;
			if (steps === 0) return;
			const zR = renderedRef.current;
			const z1 = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, zoomRef.current + steps * ZOOM_STEP));
			if (z1 === zR) return;
			zoomRef.current = z1;
			setZoom(z1);
			// Keep the frame under the pointer anchored. `dx` already includes
			// the sticky label offset and the body's current horizontal scroll,
			// so only add the extra scaled distance.
			const body = bodyRef.current;
			const lane = rulerRef.current;
			if (!body || !lane) return;
			const rect = lane.getBoundingClientRect();
			if (rect.width <= 0) return;
			const dx = e.clientX - rect.left;
			const labelW = parseFloat(getComputedStyle(body).getPropertyValue("--tl-label-w")) || 148;
			const surfaceR = Math.max(ZOOM_DEFAULT, zR);
			const surface1 = Math.max(ZOOM_DEFAULT, z1);
			const maxScroll = Math.max(0, labelW + (rect.width / surfaceR) * surface1 - body.clientWidth);
			const target = body.scrollLeft + dx * (surface1 / surfaceR - 1);
			pendingScrollRef.current = Math.max(0, Math.min(target, maxScroll));
		};
		el.addEventListener("wheel", onWheel, { passive: false });
		return () => el.removeEventListener("wheel", onWheel);
		// The ruler lane unmounts when the timeline collapses, so re-attach
		// whenever it comes back; zoom state itself lives on in the component.
	}, [expanded]);

	// Commit the gesture's scroll anchor right after the zoomed layout lands,
	// before paint — otherwise the surface would snap back to frame 0.
	useLayoutEffect(() => {
		renderedRef.current = zoom;
		if (pendingScrollRef.current == null) return;
		const body = bodyRef.current;
		if (body) {
			const max = Math.max(0, body.scrollWidth - body.clientWidth);
			body.scrollLeft = Math.max(0, Math.min(pendingScrollRef.current, max));
		}
		pendingScrollRef.current = null;
	}, [zoom]);

	// Asked at every screen refresh: a timer of a frame's length rounds to whole milliseconds, drifts over the frame's
	// edge and then skips a frame. Advance by elapsed presentation time rather than one frame per call, or a 24fps take
	// becomes slow motion when a render is late.
	useEffect(() => {
		if (!playing) return;
		const elapsedFrames = createPlaybackClock(fps, playbackSpeed, performance.now());
		// playback:summary: steps > 1 is a late tick (an estimate of dropped frames, not a measured one).
		const run = startPlaybackRun(fps, playbackSpeed);
		let id = requestAnimationFrame(function step() {
			id = requestAnimationFrame(step);
			const steps = elapsedFrames(performance.now());
			if (!steps) return;
			run.tick(steps);
			handlers.current.onAdvance?.(steps);
		});
		return () => { cancelAnimationFrame(id); run.end(); };
	}, [playing, fps, playbackSpeed]);

	useTimelineKeys(handlers);

	// Below 1× the surface still fills the viewport; the ruler exposes a wider
	// virtual frame range instead of physically shrinking into the left edge.
	const displayFrameCount = zoom < ZOOM_DEFAULT ? Math.ceil(frameCount / zoom) : frameCount;
	const surfaceZoom = Math.max(ZOOM_DEFAULT, zoom);
	const { cameraMarkers, rulerWidth } = useCameraMarkers(shots, displayFrameCount, rulerRef, expanded);
	const readout = frameReadout(frame, displayFrameCount, rulerWidth);
	const filmstrip = useFilmstrip(shotPreview);
	const labelStep = LABEL_STEPS.find((s) => (displayFrameCount - 1) / s <= MAX_LABELS) ?? LABEL_STEPS[LABEL_STEPS.length - 1];
	const labels = useMemo(() => {
		const out = [];
		for (let f = 0; f < displayFrameCount; f += labelStep) out.push(f);
		return out;
	}, [displayFrameCount, labelStep]);
	// Lane gridlines ride the same 10-frame cadence and the same framePct as
	// the ruler ticks, so lines and labels can never drift apart at any zoom.
	const gridFrames = useMemo(() => {
		const out = [];
		for (let f = 0; f < displayFrameCount; f += GRID_STEP_FRAMES) out.push(f);
		return out;
	}, [displayFrameCount]);
	// Group adjacent IK keys so dense sequences remain legible.
	const ikRuns = useMemo(() => groupKeyRuns(ikFrames), [ikFrames]);
	const camDragRef = useRef(null);
	const ikDragRef = useRef(null);
	const camSuppressClickRef = useRef(false);
	const shotBoundaryRef = useRef(null);
	const shotMoveRef = useRef(null);
	const shotSuppressClickRef = useRef(false);

	// Camera key dots re-time by dragging: the frame
	// delta comes from the pointer-down geometry so a growing timeline cannot
	// feed back into the next pointermove.
	function beginCameraKeyDrag(e, key, shotIndex) {
		if (e.button !== 0) return;
		e.stopPropagation();
		selectUnifiedShotBlock(shotIndex);
		// A 10px dot loses the pointer almost immediately without capture —
		// grab it on pointerdown so the drag survives past the marker's edge.
		e.currentTarget.setPointerCapture?.(e.pointerId);
		const lane = e.currentTarget.closest(".tl-lane");
		const rect = lane?.getBoundingClientRect();
		camDragRef.current = {
			pointerId: e.pointerId,
			startClientX: e.clientX,
			keyId: key.id,
			fromFrame: key.frame,
			shotId: shots[shotIndex]?.id,
			currentFrame: key.frame,
			laneWidth: rect?.width ?? 1,
			displayFrameCount,
			moved: false,
		};
		handlers.current.onEditGestureStart?.("camera-key");
	}

	function moveCameraKeyDrag(e) {
		const active = camDragRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		if (!active.moved) {
			if (Math.abs(e.clientX - active.startClientX) < 4) return;
			active.moved = true;
		}
		e.preventDefault();
		e.stopPropagation();
		const framesPerPixel = Math.max(0, active.displayFrameCount - 1) / Math.max(1, active.laneWidth);
		const raw = active.fromFrame + (e.clientX - active.startClientX) * framesPerPixel;
		const next = Math.max(0, Math.min(frameCount - 1, Math.round(raw)));
		if (next === active.currentFrame) return;
		const from = active.currentFrame;
		active.currentFrame = next;
		handlers.current.onCameraKeyframeMove?.(active.shotId, active.keyId, from, next);
	}

	function endCameraKeyDrag(e) {
		const active = camDragRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		if (active.moved) {
			e.preventDefault();
			e.stopPropagation();
			camSuppressClickRef.current = true;
			if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
			queueMicrotask(() => { camSuppressClickRef.current = false; });
		}
		camDragRef.current = null;
	}

	function beginIkKeyDrag(event, fromFrame) {
		if (event.button !== 0) return;
		event.stopPropagation();
		event.currentTarget.setPointerCapture?.(event.pointerId);
		const rect = event.currentTarget.closest('.tl-lane')?.getBoundingClientRect();
		ikDragRef.current = { pointerId: event.pointerId, startClientX: event.clientX, fromFrame, currentFrame: fromFrame,
			laneWidth: rect?.width ?? 1, displayFrameCount, moved: false };
		handlers.current.onEditGestureStart?.('ik-key');
	}
	function moveIkKeyDrag(event) {
		const active = ikDragRef.current;
		if (!active || event.pointerId !== active.pointerId) return;
		if (!active.moved && Math.abs(event.clientX - active.startClientX) < 1) return;
		active.moved = true; event.preventDefault(); event.stopPropagation();
		const framesPerPixel = Math.max(0, active.displayFrameCount - 1) / Math.max(1, active.laneWidth);
		const next = Math.max(0, Math.min(frameCount - 1, Math.round(active.fromFrame + (event.clientX - active.startClientX) * framesPerPixel)));
		if (next === active.currentFrame) return;
		const from = active.currentFrame, moved = handlers.current.onIkKeyframeMove?.(from, next);
		if (moved !== false) active.currentFrame = next;
	}
	function endIkKeyDrag(event) {
		const active = ikDragRef.current;
		if (!active || event.pointerId !== active.pointerId) return;
		if (active.moved) { event.preventDefault(); event.stopPropagation(); }
		else handlers.current.onScrub?.(active.fromFrame);
		if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
		ikDragRef.current = null;
	}

	function onCameraKeyClick(e, key, shotIndex) {
		e.stopPropagation();
		if (camSuppressClickRef.current) return e.preventDefault();
		selectUnifiedShotBlock(shotIndex);
		handlers.current.onScrub?.(key.frame);
	}








	function beginShotBoundaryDrag(e, shotIndex, edge) {
		if (e.button !== 0) return;
		e.preventDefault();
		e.stopPropagation();
		e.currentTarget.setPointerCapture?.(e.pointerId);
		const lane = e.currentTarget.closest(".tl-lane");
		const rect = lane?.getBoundingClientRect();
		shotBoundaryRef.current = beginEdgeDrag(shots, shotIndex, edge, { pointerId: e.pointerId, left: rect?.left ?? 0, width: rect?.width ?? 1, displayFrameCount }, e.clientX, frameCount);
		handlers.current.onEditGestureStart?.("shot-boundary");
	}

	function moveShotBoundary(e) {
		const active = shotBoundaryRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		e.preventDefault();
		e.stopPropagation();
		handlers.current.onShotBoundaryMove?.(active.shotId, active.edge, edgeDragFrame(active, e.clientX));
	}

	function endShotBoundaryDrag(e) {
		const active = shotBoundaryRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		shotBoundaryRef.current = null;
		e.currentTarget.releasePointerCapture?.(e.pointerId);
	}

	function beginShotMove(e, shot) {
		if (e.button !== 0 || e.target.closest("button, input")) return;
		const lane = e.currentTarget.closest(".tl-lane");
		const rect = lane?.getBoundingClientRect();
		const left = rect?.left ?? 0, width = rect?.width ?? 1;
		// the block keeps the spot it was grabbed at under the pointer
		const grab = frameFromClientX(e.clientX, left, width, displayFrameCount, frameCount) - shot.startFrame;
		shotMoveRef.current = { id: shot.id, pointerId: e.pointerId, startClientX: e.clientX, left, width, grab, targetFrame: shot.startFrame, moved: false };
		e.currentTarget.setPointerCapture?.(e.pointerId);
	}

	function moveShot(e) {
		const active = shotMoveRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		if (!active.moved && Math.abs(e.clientX - active.startClientX) < 4) return;
		active.moved = true;
		active.targetFrame = frameFromClientX(e.clientX, active.left, active.width, displayFrameCount, frameCount) - active.grab;
		setMovingShotId(active.id);
		e.preventDefault();
		e.stopPropagation();
	}

	function endShotMove(e) {
		const active = shotMoveRef.current;
		if (!active || e.pointerId !== active.pointerId) return;
		if (active.moved) {
			e.preventDefault();
			e.stopPropagation();
			shotSuppressClickRef.current = true;
			handlers.current.onShotMove?.(active.id, active.targetFrame);
			queueMicrotask(() => { shotSuppressClickRef.current = false; });
		}
		shotMoveRef.current = null;
		setMovingShotId(null);
		e.currentTarget.releasePointerCapture?.(e.pointerId);
	}

	function selectUnifiedShotBlock(index) {
		if (shotSuppressClickRef.current) return;
		const shot = shots[index];
		if (!shot) return;
		handlers.current.onCameraBlockSelect?.(shot.id);
		handlers.current.onShotSelect?.(shot.id);
		if (!handlers.current.onShotSelect) handlers.current.onScrub?.(shot.startFrame);
		handlers.current.onCameraMoveSelect?.();
	}

	function addShotPointFromBlock(e, shot, index) {
		if (e.button !== 0) return;
		e.preventDefault();
		e.stopPropagation();
		const keySurface = e.currentTarget.closest(".tl-shot-key-surface");
		if (!keySurface) return;
		selectUnifiedShotBlock(index);
		if (shot.camera?.mode === "rail" && shot.camera?.craneHeight) {
			// The ribbon is gone; map the click through the take's own clock:
			// surface x -> frame inside the shot -> t inside the follow range.
			const surfaceRect = keySurface.getBoundingClientRect();
			const frac = (e.clientX - surfaceRect.left) / Math.max(1, surfaceRect.width);
			const duration = Math.max(1, shot.endFrame - shot.startFrame);
			const frameInShot = frac * duration;
			const range = shot.camera?.railFollow?.mode === "range"
				? { start: shot.camera.railFollow.startFrame, end: shot.camera.railFollow.endFrame }
				: { start: 0, end: duration };
			const refusal = craneClickRefusal(shot, frameInShot, range); if (refusal) return hintBeside(keySurface, refusal);
			const t = Math.max(0, Math.min(1, (frameInShot - range.start) / Math.max(1, range.end - range.start)));
			onCranePointAdd?.(t, shot.id);
			return;
		}
		const lane = e.currentTarget.closest(".tl-lane");
		const laneRect = lane?.getBoundingClientRect();
		if (!laneRect) return;
		const target = frameFromClientX(e.clientX, laneRect.left, laneRect.width, displayFrameCount, frameCount);
		handlers.current.onCameraKeyframeAdd?.(target, shot.id);
	}

	function finishShotRename(shot, value) {
		const name = value.trim();
		if (name && name !== shot.name) handlers.current.onShotRename?.(shot.id, name);
		setRenamingShotId(null);
	}

	function frameFromEvent(e) {
		const el = rulerRef.current;
		if (!el) return frame;
		const rect = el.getBoundingClientRect();
		return frameFromClientX(e.clientX, rect.left, rect.width, displayFrameCount, frameCount);
	}

	function rootFrameFromEvent(e) {
		const rect = (e.currentTarget.closest(".tl-lane") ?? e.currentTarget).getBoundingClientRect();
		return frameFromClientX(e.clientX, rect.left, rect.width, displayFrameCount, frameCount);
	}

	// A run bar stands in for one diamond per frame, so every gesture on it has
	// to resolve WHICH frame the hand is over. Same lane pixel→frame transform
	// as the ruler, then clamped into the run the bar draws.
	function ikRunFrameFromEvent(e, run) {
		const rect = e.currentTarget.closest(".tl-lane")?.getBoundingClientRect();
		if (!rect || rect.width < 2) return run.start;
		const pointerFrame = frameFromClientX(e.clientX, rect.left, rect.width, displayFrameCount, frameCount);
		return Math.max(run.start, Math.min(run.end, pointerFrame));
	}

	function onRulerDown(e) {
		if (e.button !== 0) return;
		scrubbing.current = true;
		rulerRef.current?.setPointerCapture?.(e.pointerId);
		handlers.current.onScrub?.(frameFromEvent(e));
	}

	function onRulerMove(e) {
		if (!scrubbing.current) return;
		handlers.current.onScrub?.(frameFromEvent(e));
	}

	function onRulerUp(e) {
		if (!scrubbing.current) return;
		scrubbing.current = false;
		rulerRef.current?.releasePointerCapture?.(e.pointerId);
	}

	// Rail handles, the shot preview and shot settings all edit the shot under the playhead.
	const localCameraBlockIdx = (cameraSelected && workflowMode === "camera" ? activeShotIdx : -1);
	const cameraBlockIdx = selectedCameraBlockIdx === undefined ? (localCameraBlockIdx === -1 ? null : localCameraBlockIdx) : selectedCameraBlockIdx;
	const selectedCameraShot = cameraBlockIdx == null ? null : shots[cameraBlockIdx] ?? null;
	const railLengthByShot = useMemo(() => {
		const map = new Map();
		for (const shot of shots) {
			const rail = Array.isArray(shot.camera?.cameraRail) && shot.camera.cameraRail.length >= 2
				? buildRail(shot.camera.cameraRail)
				: null;
			if (rail) map.set(shot.id, rail.length);
		}
		return map;
	}, [shots]);
	// A curve only exists for a Shot whose camera actually rides a rail: a keyed
	// or follow camera has no dolly to time and no crane to lift.
	const shotHere = shots[activeShotIdx] ?? null;
	const curveShot = shotHere && cameraBlockMode(shotHere) === "rail" && railLengthByShot.has(shotHere.id) ? shotHere : null;
	const curveRange = useMemo(() => {
		if (!curveShot) return null;
		const duration = curveShot.endFrame - curveShot.startFrame + 1;
		const stored = curveShot.camera?.railFollow;
		if (stored?.mode === "off") return null;
		const range = stored?.mode === "range"
			? { start: Math.max(0, Math.min(duration - 1, stored.startFrame)), end: Math.max(0, Math.min(duration - 1, stored.endFrame)) }
			: { start: 0, end: duration - 1 };
		return { range, duration };
	}, [curveShot]);
	const dollyTiming = curveShot ? curveShot.camera?.dollyTiming ?? null : null;
	const curvePlayheadU = curveShot && curveRange
		? (Math.min(Math.max(0, frame - curveShot.startFrame), curveRange.duration - 1) - curveRange.range.start) / Math.max(1, curveRange.range.end - curveRange.range.start)
		: null;
	const ride = pathObject?.ride ?? null;
	// Motion and Pose own the character layer; the camera-cut tools stay out of them.
	const tracks = bodyLane ? TRACKS : [SHOTS_LANE];
	const hasCurve = shots.some(shot => cameraBlockMode(shot) === "rail" && shot.camera?.railFollow?.mode !== "off"
		&& shot.endFrame - shot.startFrame + 1 >= RAIL_FOLLOW_MIN_FRAMES && railLengthByShot.has(shot.id));
	const cameraEditor = expanded && selectedCameraShot && cameraSelected && (
		<CameraBlockEditor
			shot={selectedCameraShot}
			actions={<ShotActions shot={selectedCameraShot} shots={shots} frameCount={frameCount} handlers={handlers} />}
			previewing={playing}
			railDraw={railDraw}
			railLength={cameraRailLength}
			onChange={(patch) => handlers.current.onCameraBlockChange?.(patch)}
			onPreview={() => handlers.current.onCameraPreview?.(selectedCameraShot.id)}
			onRailDrawToggle={() => handlers.current.onCameraRailDrawToggle?.()}
			onRailDelete={() => handlers.current.onCameraRailDelete?.()}
		/>
	);
	const activeShotForCut = shots[activeShotIdx] ?? null;
	const canCutShot = Boolean(activeShotForCut && frame > activeShotForCut.startFrame && frame <= activeShotForCut.endFrame);
	return (
		<section className={"timeline v2-sequencer" + (expanded ? "" : " collapsed") + (!shots.length ? " empty-shots" : "")} data-testid="sequencer" aria-label={ko("Animation timeline", "애니메이션 타임라인")}>
			{expanded ? (
				<>
					<div className="tl-head">
						<strong className="tl-title">{ko("Sequencer", "시퀀서")}</strong>
						<div className="tl-transport" aria-label={ko("Playback transport", "재생 컨트롤")}>
							<button
								type="button"
								className="tl-btn"
								aria-label={ko("Previous frame", "이전 프레임")}
								title={ko("Previous frame (k)", "이전 프레임 (k)")}
								onClick={() => handlers.current.onStep?.(-1)}
							>
								‹
							</button>
							<button
								type="button"
								className={"tl-btn play" + (playing ? " on" : "")} data-fid="tl_play"
								aria-label={playing ? ko("Pause playback", "재생 일시중지") : ko("Play playback", "재생 시작")}
								title={ko("Play / pause (Space)", "재생/일시중지 (Space)")}
								onClick={() => handlers.current.onPlayToggle?.()}
							>
								{playing ? "❚❚" : "▶"}
							</button>
							<button
								type="button"
								className="tl-btn"
								aria-label={ko("Next frame", "다음 프레임")}
								title={ko("Next frame (j)", "다음 프레임 (j)")}
								onClick={() => handlers.current.onStep?.(1)}
							>
								›
							</button>
							<span className="tl-readout" data-testid="sequencer-frame-readout" aria-live="polite">
								<b>{String(Math.max(0, frame)).padStart(4, "0")}</b><span> / {String(Math.max(0, frameCount)).padStart(4, "0")} · {fps}fps</span>
							</span>{allowNotes && <NotePinButton />}
						</div>
						{pathObject && <ObjectPathTools object={pathObject} />}
						{cameraEditor}
						{poseTools}
						<div className="tl-sequencer-actions" role="group" aria-label={ko("Sequencer actions", "시퀀서 작업")}>
							{workflowMode === "pose" || ikMode ? null : (<>
								{shots.length > 0 && <button
									type="button"
									className="tl-seq-action cut"
									data-testid="sequencer-cut"
									disabled={!canCutShot}
									title={ko("Split the selected Camera Cut at the playhead", "선택한 카메라 컷을 재생 헤드에서 나눕니다")}
									onClick={() => activeShotForCut && handlers.current.onShotSplit?.(activeShotForCut.id)}
								>
									<ToolLabel icon="cut">{ko("Split", "나누기", "拆分")}</ToolLabel>
								</button>}
								{!shotCutDisabled && <button
									type="button"
									className="tl-seq-action"
									data-testid="sequencer-add-track"
									disabled={shotCutDisabled}
									title={ko("Add a shot at the playhead, or after the last one", "재생 위치나 마지막 샷 뒤에 샷을 추가합니다", "在播放头处或最后一个镜头之后添加镜头")}
									onClick={() => handlers.current.onShotCut?.()}
								>
									<ToolLabel icon="track">{ko("Add shot", "샷 추가", "添加镜头")}</ToolLabel>
								</button>}
							</>) }
						</div>
						<button
							type="button"
							className="tl-toggle"
							aria-expanded="true"
							aria-label={ko("Collapse timeline", "타임라인 접기")}
							title={ko("Collapse timeline", "타임라인 접기")}
							onClick={() => setExpanded(false)}
						>
							<ToolLabel icon="fold" />
						</button>
					</div>

					<div className="tl-body" ref={bodyRef}>
						<div className={"tl-surface" + (!shots.length ? " empty-shots" : "")} data-body={!bodyLane ? "none" : bodyLane.open ? "open" : "folded"} data-ride={hasCurve || !!ride || undefined} data-ride-of={ride ? "object" : undefined} data-zoomed={surfaceZoom > 1 || undefined} style={{ "--tl-zoom": surfaceZoom, "--part-rows": Math.max(1, bodyLane?.parts?.rows.length ?? 1) }}>
						<div className="tl-ruler">
								<span className="tl-ruler-label">{ko("Frame", "프레임", "帧")}</span>
							<div
								className="tl-ruler-lane"
								ref={rulerRef}
								role="slider"
								aria-label={ko("Scrub timeline", "타임라인 탐색")}
								aria-valuemin={0}
								aria-valuemax={frameCount - 1}
								aria-valuenow={frame}
								tabIndex={0}
								onPointerDown={onRulerDown}
								onPointerMove={onRulerMove}
								onPointerUp={onRulerUp}
								onPointerCancel={onRulerUp}
								onKeyDown={(e) => {
									if (e.key === "ArrowRight") {
										e.preventDefault();
										handlers.current.onStep?.(1);
									} else if (e.key === "ArrowLeft") {
										e.preventDefault();
										handlers.current.onStep?.(-1);
									}
								}}
							>
								<span className="tl-frame-box" style={{ "--tl-f": framePct(frame, displayFrameCount), ...readout?.style }} aria-hidden="true">
									{frame}
								</span>
								{labels.map((f) => (
									<span key={f} className="tl-tick" style={{ "--tl-f": framePct(f, displayFrameCount), visibility: readout?.covers(f) ? "hidden" : undefined }}>
										<i />
										{f}
									</span>
								))}
							</div>
						</div>

						{tracks.map((name) => (
							<div className={"tl-track" + (name === IK_LANE ? " ik" : "") + (name === SHOTS_LANE ? " shots" : "")} data-track-id={name} key={name}>
								<span className="tl-track-label tl-track-tree">
									{name === IK_LANE ? <BodyLane lane={bodyLane} /> : (
										<span className="tl-track-label-stack">
											<span className="tl-track-subrow">{cutsControl || <span className="tl-track-chip camera" data-lane-label="Camera Cuts">{ko("Camera Cuts", "카메라 컷")}</span>}</span>
											{ride ? <ObjectRideRows ride={ride} /> : hasCurve ? <RideRows shot={curveShot} railLength={railLengthByShot.get(curveShot?.id)} fps={fps} progress={curvePlayheadU} pointIndex={craneSelectedIndex} onPointDelete={onCranePointDelete}
												onChange={(patch) => handlers.current.onCameraBlockChange?.(patch, curveShot.id)}
												onSpeedReset={timingIsFlat(dollyTiming) ? null : () => handlers.current.onCameraBlockChange?.({ dollyTiming: null }, curveShot.id)} />
												: <span className="tl-track-subrow indent"><span className="tl-track-chip crane" data-lane-label="Keys">{ko("Keys", "카메라 키", "关键帧")}</span></span>}
										</span>
									)}
									{name === SHOTS_LANE && (
										<button
											type="button"
											className="tl-track-add cut" data-fid="shot_add"
											disabled={shotCutDisabled} data-disabled-reason={shotCutDisabled ? ko("Shots are added outside Pose and path drawing", "샷은 포즈나 경로 그리기 밖에서 추가해요", "请在姿势和路径绘制之外添加镜头") : undefined}
											title={ko("Add camera shot", "카메라 샷 추가", "添加相机镜头")}
											onClick={() => handlers.current.onShotCut?.()}
										>
											{ko("+ Add shot", "+ 샷 추가")}
										</button>
									)}
									{name === IK_LANE && ikMode && !bodyLane.parts?.rows.length && (
										<button
											className="tl-track-add ik"
											type="button"
											title={ko(`Key the current pose at frame ${frame}`, `${frame}프레임에 현재 포즈 키 추가`, `在第 ${frame} 帧为当前姿势设置关键帧`)}
											onClick={() => handlers.current.onIkKeyframeAdd?.()}
										>
											+
										</button>
									)}
									</span>
								<div
									className={name === SHOTS_LANE ? "tl-lane shots" : "tl-lane"}
									onPointerDown={name === IK_LANE ? (e) => ikLanePress(e, rootFrameFromEvent(e)) : undefined}
								>
									{gridFrames.map((f) => (
										<i key={f} className="tl-grid" style={{ "--tl-f": framePct(f, displayFrameCount) }} aria-hidden="true" />
									))}
									{name === IK_LANE && <><BodyTrack lane={bodyLane} at={f => framePct(f, displayFrameCount)} fps={fps} frameAt={rootFrameFromEvent} onScrub={(f) => handlers.current.onScrub?.(f)} /><NotePins displayFrameCount={displayFrameCount} /></>}
									{name === SHOTS_LANE && shots.length === 0 && (
										<div className="tl-shot-empty">
											<span>{ko("No shots yet — use + Add shot in the lane header to create one.", "아직 샷이 없습니다. 샷 추가를 누르면 지금 카메라로 첫 샷을 만듭니다.")}</span>
										</div>
									)}
									{name === SHOTS_LANE && shots.map((shot, index) => {
										const geometry = shotBlockGeometry(shots, index, frameCount, displayFrameCount);
										if (!geometry) return null;
										const mode = cameraBlockMode(shot);
										const follow = cameraBlockFollow(shot);
										const keyCount = shot.cameraKeys?.length ?? 0;
										const lastFrame = shot.endFrame;
										const modeLabel = mode === "rail" ? ko("RAIL", "레일", "轨道") : mode === "follow" ? ko("FOLLOW", "팔로우", "跟随") : ko(`KEYS ${keyCount}`, `키 ${keyCount}개`, `${keyCount} 个关键帧`);
										const detailLabel = mode === "rail"
											? `${follow.railStartMode === "head" ? "HEAD" : "NEAREST"} · ${(railSpeed(shot.camera, shot.endFrame - shot.startFrame + 1, railLengthByShot.get(shot.id), fps) ?? 0).toFixed(1)} m/s · PITCH ${signedDegrees(railShownPitchDeg(shot.camera, follow.pitchOffsetDeg))}${shot.camera?.head?.follow === false ? " · FIXED" : ""}`
											: mode === "follow"
												? `${Number(follow.distance).toFixed(1)} m · PITCH ${signedDegrees(follow.pitchOffsetDeg)}`
												: null;
										const durationFrames = lastFrame - shot.startFrame + 1;
										const durationS = durationFrames / Math.max(1, fps);
										const railAvailable = Array.isArray(shot.camera?.cameraRail) && shot.camera.cameraRail.length >= 2 && durationFrames >= RAIL_FOLLOW_MIN_FRAMES;
										const storedRail = shot.camera?.railFollow;
										const railRange = railAvailable
											? storedRail?.mode === "range"
												? { start: Math.max(0, Math.min(durationFrames - 1, storedRail.startFrame)), end: Math.max(0, Math.min(durationFrames - 1, storedRail.endFrame)) }
												: { start: 0, end: durationFrames - 1 }
											: null;
										const railOff = storedRail?.mode === "off" || mode !== "rail";
										const localProgress = frame - shot.startFrame;
										return (
											<div
												key={shot.id}
												className={"tl-shot-block" + (index === cameraBlockIdx ? " selected" : "") + (index === activeShotIdx ? " active" : "") + (movingShotId === shot.id ? " moving" : "") + (!railOff && railRange && railLengthByShot.has(shot.id) ? " has-dolly" : "")}
												style={shotStripStyle(geometry, displayFrameCount)}
												title={`${shot.name} · ${shot.startFrame}–${lastFrame} · ${modeLabel}${detailLabel ? ` · ${detailLabel}` : ""}`}
												onPointerDown={(e) => beginShotMove(e, shot)}
												onPointerMove={moveShot}
												onPointerUp={endShotMove}
												onPointerCancel={endShotMove}
												onClick={() => selectUnifiedShotBlock(index)}
												onDoubleClick={(e) => { e.stopPropagation(); setRenamingShotId(shot.id); }}
											>
												<button
														type="button"
														className="tl-shot-edge start"
														aria-label={ko(`Resize start of ${shot.name}`, `${shot.name} 시작 조절`, `调整 ${shot.name} 的起点`)}
														onPointerDown={(e) => beginShotBoundaryDrag(e, index, "start")}
														onPointerMove={moveShotBoundary}
														onPointerUp={endShotBoundaryDrag}
														onPointerCancel={endShotBoundaryDrag}
													>
													</button>
												<button
													type="button"
													className="tl-shot-edge end"
													aria-label={ko(`Resize end of ${shot.name}`, `${shot.name} 끝 조절`, `调整 ${shot.name} 的终点`)}
													onPointerDown={(e) => beginShotBoundaryDrag(e, index, "end")}
													onPointerMove={moveShotBoundary}
													onPointerUp={endShotBoundaryDrag}
													onPointerCancel={endShotBoundaryDrag}
												>
												</button>
												{filmstrip && <ShotFilmstrip shot={shot} queue={filmstrip} aspect={shotPreview.aspect} />}
												<ShotTitle shot={shot} index={index} duration={durationS.toFixed(1)} mode={mode} renaming={renamingShotId === shot.id}
													onFinish={value => finishShotRename(shot, value)} />
										{/* Stop graph gestures before they reach the shot's trim and reorder handlers. */}
										{!railOff && railRange && railLengthByShot.has(shot.id) && ["height", "speed"].map((lane) => (
											<div
												key={lane}
												className={"sg-shot " + lane}
												title={lane === "height"
													? ko("Camera height — drag a point, click empty time to add one", "카메라 높이 — 점을 끌어 조절, 빈 시간을 클릭해 추가", "摄像机高度 — 拖动点调整，点击空白处添加")
													: ko("Camera speed — drag the line; double-click holds the spot passed at that moment", "카메라 속도 — 선을 끌어 조절, 더블클릭하면 그 순간 지나는 자리를 고정", "摄像机速度 — 拖动曲线；双击固定该时刻经过的位置")}
												onPointerDown={(event) => event.stopPropagation()}
												onClick={(event) => event.stopPropagation()}
												onDoubleClick={(event) => event.stopPropagation()}
											>
												{lane === "height" ? (
													<CraneHeightEditor
														crane={shot.camera.craneHeight}
														railRange={railRange}
														durationFrames={durationFrames}
														selectedIndex={index === activeShotIdx ? craneSelectedIndex : null}
														onSelect={(pointIndex) => { selectUnifiedShotBlock(index); onCranePointSelect?.(pointIndex, shot.id); }}
														onAddPoint={(t) => { selectUnifiedShotBlock(index); onCranePointAdd?.(t, shot.id); }}
														onChangePoints={(points) => handlers.current.onCameraBlockChange?.({ craneHeight: { points } }, shot.id, { dragging: true })}
														onDragGiveUp={onCameraDragGiveUp}
													/>
												) : (
													<SpeedGraph
														timing={shot.camera?.dollyTiming ?? null}
														windowStart={durationFrames > 1 ? railRange.start / (durationFrames - 1) : 0}
														windowFrac={durationFrames > 1 ? Math.max(1, railRange.end - railRange.start) / (durationFrames - 1) : 1}
														frame={Math.min(Math.max(0, localProgress), Math.max(0, durationFrames - 1))}
														frameCount={durationFrames}
														averageSpeed={railLengthByShot.get(shot.id) / Math.max(1 / fps, (railRange.end - railRange.start) / fps)}
														onGestureStart={() => { if (index !== activeShotIdx) selectUnifiedShotBlock(index); }}
														onChange={(timing, options) => handlers.current.onCameraBlockChange?.({ dollyTiming: timingIsFlat(timing) ? null : timing }, shot.id, options)}
														onDragGiveUp={onCameraDragGiveUp}
													/>
												)}
											</div>
										))}
											{/* Camera-key authoring remains separate from the crane graph so
												    one gesture cannot both reorder a shot and edit a curve. */}
												<button
													type="button"
													className="tl-shot-key-surface" data-fid="camera_key_add"
													aria-label={shot.camera?.mode === "rail" && shot.camera?.craneHeight
														? ko(`Add crane point in ${shot.name}`, `${shot.name}에 크레인 점 추가`, `在 ${shot.name} 中添加摇臂点`)
														: ko(`Add camera key in ${shot.name}`, `${shot.name}에 카메라 키 추가`, `在 ${shot.name} 中添加摄像机关键帧`)}
													title={shot.camera?.mode === "rail" && shot.camera?.craneHeight
														? ko("Click the crane graph to add a point; click a point and drag it to change height", "크레인 그래프를 클릭해 점 추가 · 점을 눌러 끌어 높이 조절")
														: ko("Click at a frame to store the current camera framing", "프레임 위치를 클릭해 현재 카메라 프레이밍을 저장합니다")}
													onClick={(event) => addShotPointFromBlock(event, shot, index)}
													onDoubleClick={(event) => event.stopPropagation()}
												/>
											</div>
										);
									})}
									{name === SHOTS_LANE && ride && (
										<div className="tl-object-ride" data-testid="object-ride" style={{ right: `${(1 - framePct(frameCount - 1, displayFrameCount)) * 100}%` }} onPointerDown={(event) => event.stopPropagation()}>
											<div className="sg-shot height" title={ko("Object height — drag a point, click an empty spot to add one", "물체 높이 — 점을 끌어 조절, 빈 곳을 클릭해 추가", "物体高度 — 拖动点调整，点击空白处添加")}>
												<CraneHeightGraph crane={{ points: ride.heights }} railRange={{ start: 0, end: ride.pace.window * (frameCount - 1) }} durationFrames={frameCount} selectedIndex={ride.pointIndex}
													onSelect={ride.pick} onAddPoint={ride.addPoint} onChangePoints={(points) => ride.setHeights(points, { dragging: true })} onDragGiveUp={ride.giveUp} least={0} heightAt={ride.heightAt} />
											</div>
											<div className="sg-shot speed" title={ko("Object speed — drag the line; double-click holds the spot passed at that moment", "물체 속도 — 선을 끌어 조절, 더블클릭하면 그 순간 지나는 자리를 고정", "物体速度 — 拖动曲线；双击固定该时刻经过的位置")}>
												<SpeedGraph timing={ride.timing} windowFrac={ride.pace.window} frame={frame} frameCount={frameCount} averageSpeed={ride.pace.speed} onChange={ride.setTiming} onDragGiveUp={ride.giveUp} />
											</div>
											<span className="tl-ride-of">{pathObject.name} · {ride.pace.length.toFixed(1)} m</span>
										</div>
									)}
									{name === IK_LANE && !bodyLane.parts?.rows.length &&
										ikRuns.flatMap((run) => (run.length < KEY_RUN_MIN
											// One or two keys still read as keys — draw them as before.
											? Array.from({ length: run.length }, (_, i) => run.start + i).map((f) => (
												<span
													// by its place among the keys: a key that is dragged to another frame stays the mark under the pointer
													key={"key:" + ikFrames.indexOf(f)}
													className={"tl-marker ik" + (f === frame ? " current" : "")}
													style={{ "--tl-f": framePct(f, displayFrameCount) }}
													title={ko(`Full-body IK key at frame ${f} — click to jump, right-click to remove`, `${f}프레임 전신 IK 키 — 클릭해 이동, 우클릭으로 삭제`, `第 ${f} 帧的全身 IK 关键帧 — 点击跳转，右键删除`)}
													onPointerDown={(e) => beginIkKeyDrag(e, f)}
													onPointerMove={moveIkKeyDrag}
													onPointerUp={endIkKeyDrag}
													onPointerCancel={endIkKeyDrag}
													onContextMenu={(e) => {
														e.preventDefault();
														e.stopPropagation();
														handlers.current.onIkKeyframeRemove?.(f);
													}}
												/>
											))
											// A baked span is ONE bar. Both gestures still address a single
											// frame — the one under the pointer — so nothing a diamond could
											// do is lost, it just stops shouting.
											: [(
												<span
													key={`run:${run.start}`}
													className={"tl-ik-run" + (frame >= run.start && frame <= run.end ? " current" : "")}
													style={{ "--tl-f": framePct(run.start, displayFrameCount), "--tl-f2": framePct(run.end, displayFrameCount) }}
													title={ko(`IK keys ${run.start}–${run.end} (${run.length}) — click to jump to that frame, right-click to remove that frame's key`,
														`IK 키 ${run.start}–${run.end} (${run.length}) — 클릭해 그 프레임으로 이동, 우클릭으로 그 프레임의 키 삭제`,
														`IK 关键帧 ${run.start}–${run.end}（${run.length}）— 点击跳转到该帧，右键删除该帧的关键帧`)}
													onPointerDown={(e) => {
														if (e.button !== 0) return;
														e.stopPropagation();
														handlers.current.onScrub?.(ikRunFrameFromEvent(e, run));
													}}
													onContextMenu={(e) => {
														e.preventDefault();
														e.stopPropagation();
														handlers.current.onIkKeyframeRemove?.(ikRunFrameFromEvent(e, run));
													}}
												>
													<i className="tl-ik-run-cap start" aria-hidden="true" />
													<i className="tl-ik-run-cap end" aria-hidden="true" />
													{frame >= run.start && frame <= run.end && (
														<i
															className="tl-ik-run-at"
															style={{ "--tl-f": run.end > run.start ? (frame - run.start) / (run.end - run.start) : 0 }}
															aria-hidden="true"
														/>
													)}
												</span>
											)]))}
									{name === SHOTS_LANE && shots.flatMap((shot, index) => cameraMarkers[index].map(({ key, style, grouped }) => (
										<span
											key={`${shot.id}:${key.id ?? key.frame}`}
											className="tl-marker cam" data-edge={key.frame <= shot.startFrame ? "start" : key.frame >= shot.endFrame ? "end" : undefined}
											style={style} data-grouped={grouped || undefined} data-current={frame === key.frame || undefined}
											title={ko(`Camera key at frame ${key.frame} — click to jump, drag to re-time, right-click to remove`, `${key.frame}프레임 카메라 키 — 클릭해 이동, 드래그로 타이밍 변경, 우클릭으로 삭제`, `第 ${key.frame} 帧的摄像机关键帧 — 点击跳转，拖动调整时间，右键删除`)}
											onPointerDown={(e) => beginCameraKeyDrag(e, key, index)}
											onPointerMove={moveCameraKeyDrag}
											onPointerUp={endCameraKeyDrag}
											onPointerCancel={endCameraKeyDrag}
											onClick={(e) => onCameraKeyClick(e, key, index)}
											onContextMenu={(e) => {
												e.preventDefault();
												e.stopPropagation();
												handlers.current.onCameraKeyframeRemove?.(shot.id, key.id);
											}}
										/>
									)))}
								</div>
							</div>
						))}

						<div className="tl-playhead" style={{ "--tl-f": framePct(frame, displayFrameCount) }} aria-hidden="true" />
						</div>
					</div>
				</>
			) : (
				<div className="tl-collapsed">{poseTools}
					<button
						type="button"
						className="tl-toggle"
						aria-expanded="false"
						aria-label={ko("Expand timeline", "타임라인 펼치기")}
						title={ko("Expand timeline", "타임라인 펼치기")}
						onClick={() => setExpanded(true)}
					>
						<ToolLabel icon="chevron" />
					</button>
				</div>
			)}
		</section>
	);
}
