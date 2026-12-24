import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useFrame } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { aimAt } from "./controls.jsx";
import { PLAN_LAYER } from "./dualview.jsx"; import { createFloorRaycastTools, floorPointAt } from "./floor-raycast.js";
import { EMPTY_MARKER_SIZE, isEmptyObject, objectSize } from "./scene-objects.js";
import { displayObjectLabel } from "./object-catalog.jsx";
import { ko } from "./locale.js";
import { RAIL_INK, RailStroke } from "./scene-node/rail-guide.jsx";
import { isProxyFigure } from "./scenes.js";
import { prepareRailBend } from "./camera-follow.js";
import { MARK_GAP, MAX_PATH_MARKS, MAX_PATH_POINTS, nearestPathFraction, pathCurve, pathMarkFractions, pathPointAtFraction } from "./object-path.js";
import { WORLD } from "./world-scale.js"; import { usePlanNavigation } from "./plan-navigation.js"; import { planPixel, travelPoints } from "./plan-view.js"; import { castAimPoint } from "./camera-direction.js";
import { CameraMark, CastMark, GRAB_PX, HANDLE_GRAB_PX, HANDLE_PX, PlanText, PropKnob, StopMark, SunMark, WayMark } from "./plan-marks.jsx";

const ROOM_LIMIT = WORLD.position; // keeps dragged things on the open stage
const ACTOR_LIMIT = 4; // matches the Subject sliders' range
// The picture is the set's own; the marks over it are the camera's white, a colour for each of the cast and amber for
// what is picked, as in the 3D view.
const CAMERA_COLOR = "#e6e6e6";
const SUBJECT_ONE_COLOR = "#3f83ee";
const SUBJECT_TWO_COLOR = "#e0565f";
const SELECTED_COLOR = "#efbd63";
const LIGHT_COLOR = "#f2b544";

/** yaw that makes the character's local +Z face the given direction */
const yawToward = (dx, dz) => Math.atan2(dx, dz);
const wrapDeg = (deg) => ((((deg + 180) % 360) + 360) % 360) - 180;
/** world position of a puck's facing handle */
const handleAt = (e) => ({ x: e.x + e.handleDist * Math.sin(e.yaw), z: e.z + e.handleDist * Math.cos(e.yaw) });
const insideFootprint = (point, entity, padding = 0.2) => {
	const dx = point.x - entity.x;
	const dz = point.z - entity.z;
	const cos = Math.cos(entity.yaw);
	const sin = Math.sin(entity.yaw);
	const localX = dx * cos - dz * sin;
	const localZ = dx * sin + dz * cos;
	return (
		Math.abs(localX) <= entity.footprint.width / 2 + padding &&
		Math.abs(localZ) <= entity.footprint.depth / 2 + padding
	);
};

/** The picture's two sides from its middle, by its own ratio and lens shift (applyCameraOptics). */
function pictureSides(fovDeg, aspect, shiftX) {
	const wide = Math.tan((fovDeg * Math.PI) / 180 / 2) * aspect;
	return [Math.atan(wide * (1 + 2 * shiftX)), Math.atan(wide * (1 - 2 * shiftX))];
}

/** What is picked on the board: its footprint, its name and the knob it is turned by. An Empty has its marker's size. */
function PickedFootprint({ object, board, turning }) {
	const { width, depth } = isEmptyObject(object) ? { width: EMPTY_MARKER_SIZE, depth: EMPTY_MARKER_SIZE } : objectSize(object);
	const rotation = (object.rot * Math.PI) / 180, x = width / 2, z = depth / 2;
	return (
		<group position={[object.x, 0.04, object.z]} rotation={[0, rotation, 0]}>
			<mesh rotation={[-Math.PI / 2, 0, 0]} renderOrder={10}>
				<planeGeometry args={[width, depth]} />
				<meshBasicMaterial color={SELECTED_COLOR} transparent opacity={0.1} depthWrite={false} depthTest={false} toneMapped={false} />
			</mesh>
			<Line points={[[-x, 0, -z], [x, 0, -z], [x, 0, z], [-x, 0, z], [-x, 0, -z]]} color={SELECTED_COLOR} lineWidth={1.25} transparent depthWrite={false} depthTest={false} toneMapped={false} renderOrder={11} />
			<PropKnob board={board} depth={depth} color={SELECTED_COLOR} turning={turning} />
			<group rotation={[0, -rotation, 0]}>
				<PlanText board={board} position={[0, 0, -Math.hypot(x * Math.sin(rotation), z * Math.cos(rotation))]} z={-10} color={SELECTED_COLOR}>{displayObjectLabel(object.name).slice(0, 24)}</PlanText>
			</group>
		</group>
	);
}

const WAYPOINT_COLOR = "#2c9c78";
const SUBJECT_PATH_COLOR = "#35b3a6";

/** Subject track endpoints shown while composing a camera rail. The direct
 * start-to-end vector gives the operator one unambiguous travel direction. */
function SubjectMovementGuide({ track, board, labels }) {
	if (!track?.length) return null;
	const start = track[0], end = track[track.length - 1], moving = Math.hypot(end.x - start.x, end.z - start.z) > 0.05;
	const place = (name, point) => `${name} (${point.x.toFixed(1)}, ${point.z.toFixed(1)})`;
	return (
		<group>
			<Line points={[[start.x, 0.041, start.z], [end.x, 0.041, end.z]]} color={SUBJECT_PATH_COLOR} lineWidth={1.25} transparent opacity={0.8} depthWrite={false} depthTest={false} toneMapped={false} renderOrder={9} />
			{moving && <WayMark board={board} from={start} to={end} color={SUBJECT_PATH_COLOR} />}
			<StopMark board={board} position={[end.x, 0.055, end.z]} color={SUBJECT_PATH_COLOR} />
			{labels && !moving && <PlanText board={board} position={[start.x, 0.06, start.z]} z={-20} color={SUBJECT_PATH_COLOR}>{ko("PLAYER STILL", "플레이어 정지")}</PlanText>}
			{labels && moving && <>
				<PlanText board={board} position={[start.x, 0.06, start.z]} z={18} color={SUBJECT_PATH_COLOR}>{place(ko("PATH START", "경로 시작"), start)}</PlanText>
				<PlanText board={board} position={[end.x, 0.06, end.z]} z={18} color={SUBJECT_PATH_COLOR}>{place(ko("PATH END", "경로 끝"), end)}</PlanText>
			</>}
		</group>
	);
}

/**
 * A scene object's travel path on the plan board. The camera's rail is white;
 * a prop's route gets its own green so the two never read as the same
 * instruction at a glance.
 */
const OBJECT_PATH_COLOR = "#6fcf97";
const OBJECT_PATH_SELECTED_COLOR = "#ffb454";
const OBJECT_PATH_LIT_COLOR = "#d4f7e2";
// How near the floor pointer must be to grab a route point, in metres and at least in pixels.
const PATH_POINT_GRAB = 0.34, PATH_POINT_GRAB_PX = 9;
function ObjectPathLine({ path, board, selectedIndex = null, hoverIndex = null, lit = false }) {
	const curve = useMemo(() => (path?.points?.length > 1 ? pathCurve(path) : null), [path]);
	const marks = useMemo(() => (path ? pathMarkFractions(path).map((t) => pathPointAtFraction(path, t)) : []), [path]);
	if (!curve || curve.points.length < 2) return null;
	return (
		<group>
			{/* The camera rail's own line: the curve the object travels, with the
			    same start dot, heading arrow and end dot. Only the colour is the
			    prop's. */}
			<CameraRailLine board={board} points={curve.points} color={lit ? OBJECT_PATH_LIT_COLOR : OBJECT_PATH_COLOR} />
			{/* The marks, like the rail's crane dots: the ends plus any added by
			    double-clicking the line. These are what the board lets you grab. */}
			{marks.map((point, index) => point && (
				<StopMark key={index} board={board} position={[point.x, 0.042, point.z]} r={index === selectedIndex || index === hoverIndex ? 4.5 : 3.5}
					color={index === selectedIndex ? OBJECT_PATH_SELECTED_COLOR : index === hoverIndex ? OBJECT_PATH_LIT_COLOR : "#2f8f5b"} />
			))}
		</group>
	);
}

function CameraRailLine({ points, board, live = false, color = null }) {
	if (!points || points.length < 2) return null;
	const first = points[0], last = points[points.length - 1], ink = color ?? RAIL_INK;
	const middle = Math.floor((points.length - 1) / 2);
	const stroke = points.map(point => [point.x, 0.03, point.z]);
	return (
		<group>
			{color ? (
				<Line points={stroke} color={color} lineWidth={1.5} transparent opacity={0.9} depthWrite={false} depthTest={false} toneMapped={false} renderOrder={9} />
			) : <RailStroke points={stroke} plan active={live} />}
			{!live && <WayMark board={board} from={points[middle]} to={points[middle + 1]} color={ink} />}
			{!live && [first, last].map((end, i) => <StopMark key={i} board={board} position={[end.x, 0.04, end.z]} color={ink} order={10} />)}
		</group>
	);
}

/**
 * The root path: numbered dots at each waypoint's floor position, connected
 * in chronological frame order. Lies flat on the deck like the pucks, so it
 * reads from straight above and never enters shot-camera exports.
 */
function WaypointPath({ waypoints, start, board }) {
	const pathPoints = useMemo(() => [{ x: start.x, z: start.z }, ...waypoints], [start.x, start.z, waypoints]);

	return (
		<group>
			{pathPoints.length > 1 && (
				<Line points={pathPoints.map((point) => [point.x, 0.02, point.z])} color={WAYPOINT_COLOR} lineWidth={1.5} transparent opacity={0.9} depthWrite={false} depthTest={false} renderOrder={9} />
			)}
			{waypoints.map((w, i) => <StopMark key={w.id} board={board} position={[w.x, 0.045, w.z]} r={6.5} number={i + 1} color={WAYPOINT_COLOR} />)}
		</group>
	);
}

/**
 * Top-down staging board. Drag a puck to move it, drag its handle to turn it.
 *
 * Picking is analytic rather than raycast-against-meshes: the board lives in a
 * second viewport with its own camera, and R3F's event system only knows about
 * the default one. Everything here sits on the y=0 plane, so a ground-plane
 * intersection plus circle tests is both simpler and exact.
 *
 * Dragging is tracked on `window`, not on the host element: an element only
 * reports moves that still hit it, so a fast drag off the edge silently strands
 * the puck.
 */
export function PlanBoard({ hostRef, planCamRef, shotCamRef, look, fovDeg, shotAspect = 16 / 9, shotShiftX = 0, cameraSelected = false, characters = [], characterPlacements = [], onMoveCharacter, onCharacterGestureStart, onCameraGestureStart, pathStart = null, waypoints, onSelectEntity, sceneObjects = [], drawnObjects = sceneObjects, selectedSceneObjectId, onMoveSceneObject, onObjectMoveStart, onObjectMoveEnd, cameraRailPoints = null, railDraw = false, onRailStroke, pathDraw = false, onPathStroke, objectPath = null, objectPathSelectedIndex = null, onObjectPathPointSelect, onObjectPathChange, onObjectPathMarkInsert, onObjectPathGestureStart, onObjectPathGestureEnd, subjectTrack = null, onCameraChange, keyLight = null, planZoom = 1, onPlanZoom, planOpen = false, cast = null }) {
	characters = characters.map(entry => {
		const placement = isProxyFigure(entry) && characterPlacements.find(view => view.id === entry.id);
		return placement ? { ...entry, x: placement.position[0], z: placement.position[2], rot: placement.rot } : entry;
	});
	const [drag, setDrag] = useState(null); // { id, mode }
	// live stroke while the rail is being drawn; world XZ, display only
	const [railStroke, setRailStroke] = useState(null);
	// the route mark under the pointer, for the hover highlight
	const [hoverMark, setHoverMark] = useState(null);
	// the camera or cast member the pointer is near: its turning knob shows
	const [nearId, setNearId] = useState(null);
	// The pointer is on the route where a double-click would still drop a dot.
	const [hoverLine, setHoverLine] = useState(false);
	const rootRef = useRef();
	const camPos = useRef();
	const camRot = useRef();
	const dragRef = useRef(null);
	const tools = useMemo(() => createFloorRaycastTools(), []);
	const castTravel = () => (cast ? travelPoints(cast.characters.filter((entry) => !entry.hidden).map((entry) => entry.id), cast.frameCount, (id, frame) => castAimPoint(id, frame, cast)) : []);
	const isPanMove = usePlanNavigation({ hostRef, planCamRef, planZoom, onPlanZoom, open: planOpen, content: () => (latest.current.railDraw ? { targets: targets().filter((entry) => !entry.objectId), track: subjectTrack, travel: castTravel(), rail: cameraRailPoints } : { targets: targets(), waypoints: latest.current.waypoints, track: subjectTrack, travel: castTravel(), rail: cameraRailPoints, objects: latest.current.sceneObjects }) });

	// The overlay belongs to the plan camera alone. Without this the pucks would
	// be drawn flat across the floor of the shot — and into exported frames.
	useLayoutEffect(() => {
		rootRef.current?.traverse((o) => o.layers.set(PLAN_LAYER));
	});

	// The drag listeners must never be re-registered mid-drag: their cleanup
	// clears dragRef, so a dep that changes while dragging (charA.x does, on the
	// very first move) would kill the drag after one frame. Read live values
	// through a ref and keep the effect's deps stable.
	const latest = useRef({ objectPath, objectPathSelectedIndex, onObjectPathPointSelect, onObjectPathChange, onObjectPathMarkInsert, onObjectPathGestureStart, onObjectPathGestureEnd, characters, waypoints, onMoveCharacter, onCharacterGestureStart, onCameraGestureStart, onSelectEntity, sceneObjects, drawnObjects, selectedSceneObjectId, onMoveSceneObject, onObjectMoveStart, onObjectMoveEnd, railDraw, onRailStroke, pathDraw, onPathStroke, onCameraChange });
	latest.current = { objectPath, objectPathSelectedIndex, onObjectPathPointSelect, onObjectPathChange, onObjectPathMarkInsert, onObjectPathGestureStart, onObjectPathGestureEnd, characters, waypoints, onMoveCharacter, onCharacterGestureStart, onCameraGestureStart, onSelectEntity, sceneObjects, drawnObjects, selectedSceneObjectId, onMoveSceneObject, onObjectMoveStart, onObjectMoveEnd, railDraw, onRailStroke, pathDraw, onPathStroke, onCameraChange };

	/** Everything a press can take. `unit`: metres in one pixel of the board, which the marks and their handles are measured in. */
	const targets = (unit = planPixel(planCamRef.current, hostRef.current)) => {
		const cast = latest.current.characters;
		const cam = shotCamRef.current;
		const out = [];
		if (cam) out.push({ id: "cam", x: cam.position.x, z: cam.position.z, yaw: look.current.yaw, handleDist: HANDLE_PX * unit });
		cast.forEach((entry, listIndex) => {
			if (entry.hidden) return;
			out.push({
				id: listIndex === 0 ? "a" : listIndex === 1 ? "b" : `char:${entry.id}`,
				charId: entry.id,
				x: entry.x,
				z: entry.z,
				yaw: (entry.rot * Math.PI) / 180,
				handleDist: HANDLE_PX * unit,
			});
		});
		// On a route a thing is drawn away from its record: it is picked where it is drawn, and a drag moves the record by as much.
		const drawn = new Map(latest.current.drawnObjects.map((object) => [object.id, object]));
		for (const object of latest.current.sceneObjects) {
			const { x, z, rot } = drawn.get(object.id) ?? object;
			// An Empty has no footprint; it is picked by its marker's size.
			const size = isEmptyObject(object) ? { width: EMPTY_MARKER_SIZE, depth: EMPTY_MARKER_SIZE } : objectSize(object);
			const { width, depth } = size;
			out.push({
				id: `object:${object.id}`,
				objectId: object.id,
				x, z, yaw: (rot * Math.PI) / 180,
				away: { x: x - object.x, z: z - object.z, rot: rot - object.rot },
				footprint: { width, depth },
				handleDist: depth / 2 + 14 * unit,
				selected: object.id === latest.current.selectedSceneObjectId,
			});
		}
		return out;
	};

	const aimTarget = () => {
		const cast = latest.current.characters.filter((entry) => !entry.hidden);
		const y = 1.35;
		if (!cast.length) return { x: 0, y, z: 0 };
		// The camera aims at the middle of the whole visible cast, not just
		// the legacy two-shot pair.
		const mid = cast.reduce((acc, entry) => ({ x: acc.x + entry.x / cast.length, z: acc.z + entry.z / cast.length }), { x: 0, z: 0 });
		return { x: mid.x, y, z: mid.z };
	};

	useFrame(() => {
		const cam = shotCamRef.current;
		if (!cam || !camPos.current || !camRot.current) return;
		camPos.current.position.set(cam.position.x, 0, cam.position.z);
		camRot.current.rotation.y = look.current.yaw;
	});

	useEffect(() => {
		const host = hostRef.current;
		if (!host) return undefined;
		const snap = (v, limit) => THREE.MathUtils.clamp(Math.round(v / 0.05) * 0.05, -limit, limit);

		/** pointer -> a point on the floor, seen through the plan camera */
		const toFloor = (event) => floorPointAt(event, host, planCamRef.current, tools);

		const pathGrab = () => Math.max(PATH_POINT_GRAB, PATH_POINT_GRAB_PX * planPixel(planCamRef.current, host));
		const pick = (p) => {
			const unit = planPixel(planCamRef.current, host), grab = pathGrab();
			// Overlapping pucks (S1 sitting on the camera, like a close-up
			// setup): the FIRST list entry used to win, so grabbing S1 near the
			// cam moved the camera instead and the character never budged —
			// "the puck doesn't move". Pick the NEAREST target instead.
			// A route's own points outrank pucks: they are smaller, they sit on
			// top of the deck, and a press near one is always meant for it.
			const route = latest.current.objectPath;
			if (route && route.points?.length >= 2) {
				let nearest = null;
				pathMarkFractions(route).forEach((t, i) => {
					const at = pathPointAtFraction(route, t);
					if (!at) return;
					const d = (p.x - at.x) ** 2 + (p.z - at.z) ** 2;
					if (d < grab * grab && (!nearest || d < nearest.d)) nearest = { d, index: i };
				});
				if (nearest) return { id: `path:${nearest.index}`, mode: "pathPoint", origin: { pathIndex: nearest.index } };
			}
			const list = targets(unit);
			let best = null;
			for (const e of list) {
				const h = handleAt(e);
				const dh = (p.x - h.x) ** 2 + (p.z - h.z) ** 2;
				if ((!e.objectId || e.selected) && dh < (HANDLE_GRAB_PX * unit) ** 2 && (!best || dh < best.d)) best = { id: e.id, mode: "turn", origin: e, d: dh };
				const db = (p.x - e.x) ** 2 + (p.z - e.z) ** 2;
				const bodyHit = e.objectId ? insideFootprint(p, e) : db < (GRAB_PX * unit) ** 2;
				if (bodyHit && (!best || db < best.d)) best = { id: e.id, mode: "move", origin: e, d: db };
			}
			if (best) return { id: best.id, mode: best.mode, origin: best.origin };
			return null;
		};

		/** The camera or cast member the pointer is on or beside, out to its knob. */
		const nearestMark = (p) => {
			const unit = planPixel(planCamRef.current, host), away = (e) => Math.hypot(p.x - e.x, p.z - e.z);
			const best = targets(unit).filter((e) => !e.objectId && away(e) < (HANDLE_PX + HANDLE_GRAB_PX) * unit).sort((a, b) => away(a) - away(b))[0];
			return best?.id ?? null;
		};

		const onLeave = () => setNearId(null);

		const onDown = (event) => {
			if (event.button !== 0) return;
			// Rail drawing and object-path drawing share one stroke gesture:
			// a stroke starts anywhere on the deck, so puck picking would
			// fight every stroke that crosses one.
			const strokeTool = latest.current.railDraw ? "rail" : latest.current.pathDraw ? "path" : null;
			if (strokeTool) {
				const start = toFloor(event);
				if (!start) return;
				event.preventDefault();
				event.stopPropagation();
				dragRef.current = { mode: strokeTool, stroke: [{ x: start.x, z: start.z }] };
				setDrag({ id: strokeTool, mode: strokeTool });
				setRailStroke([{ x: start.x, z: start.z }]);
				host.style.cursor = "crosshair";
				return;
			}
			const p = toFloor(event);
			const grip = p && pick(p);
			if (!grip) return;
			event.preventDefault();
			event.stopPropagation();
			dragRef.current = grip;
			setDrag({ id: grip.id, mode: grip.mode });
			if (grip.mode === "pathPoint") latest.current.onObjectPathPointSelect?.(grip.origin.pathIndex);
			else latest.current.onSelectEntity?.(grip.id);
			// Scene-object grips only: select FIRST (the call above), then
			// begin — App's select handler settles any open transaction, so
			// beginning before the select would leak the freshly-issued token
			// instantly (plan §6.4). Camera and character grips
			// write separate state and must never open a scene transaction.
			if (grip.mode === "pathPoint") {
				// One undo entry per mark drag, like every other plan gesture.
				latest.current.onObjectPathGestureStart?.();
				// The bend this drag applies (the camera rail's own preparation):
				// the route's points around the mark follow, fading out by the
				// neighbouring marks.
				const route = latest.current.objectPath;
				const fractions = pathMarkFractions(route);
				const base = pathPointAtFraction(route, fractions[grip.origin.pathIndex]);
				const bend = base && prepareRailBend(route.points, base, fractions.map((t) => ({ t })), grip.origin.pathIndex, { maxControls: MAX_PATH_POINTS });
				dragRef.current.bend = bend;
				dragRef.current.pressed = { x: p.x, z: p.z };
			} else if (grip.origin.objectId) {
				dragRef.current.token = latest.current.onObjectMoveStart?.({
					owner: "plan",
					cancel: () => teardownDrag(grip),
				});
			} else if (grip.origin.charId) {
				// One undo entry per character gesture: App snapshots the cast
				// here, the drag's per-tick moves then apply on top.
				latest.current.onCharacterGestureStart?.();
			} else if (grip.id === "cam") {
				// The camera puck writes shot framing (move AND turn), so its
				// gesture opens a shot-level entry before the first commit.
				latest.current.onCameraGestureStart?.();
			}
			host.style.cursor = grip.mode === "turn" ? "ew-resize" : "grabbing";
		};

		// hover is the only cue that these are handles at all
		const onHover = (event) => {
			if (dragRef.current) return;
			if (latest.current.railDraw || latest.current.pathDraw) {
				host.style.cursor = "crosshair";
				return;
			}
			const p = toFloor(event);
			const grip = p && pick(p);
			const markIndex = grip?.mode === "pathPoint" ? grip.origin.pathIndex : null;
			setHoverMark((current) => (current === markIndex ? current : markIndex));
			setNearId(p ? nearestMark(p) : null);
			// The route answers too: it brightens and the cursor says "copy" while a
			// double-click here would still add a dot.
			let addable = false;
			const route = latest.current.objectPath;
			if (!grip && p && route && route.points?.length >= 2) {
				const fractions = pathMarkFractions(route);
				if (fractions.length < MAX_PATH_MARKS) {
					const best = nearestPathFraction(route, (point) => ({ x: point.x, y: point.z }), p.x, p.z);
					addable = !!best && best.d <= pathGrab() && !fractions.some((entry) => Math.abs(entry - best.t) < MARK_GAP + 0.01);
				}
			}
			setHoverLine((current) => (current === addable ? current : addable));
			host.style.cursor = addable
				? "copy"
				: !grip
					? "default"
					: grip.mode === "turn"
						? "ew-resize"
						: "grab";
		};

		const onMove = (event) => {
			const grip = dragRef.current;
			if (!grip || isPanMove(event)) return;
			const p = toFloor(event);
			if (!p) return;

			if (grip.mode === "rail" || grip.mode === "path") {
				// sample sparsely; RDP simplifies the rest on commit
				const tail = grip.stroke[grip.stroke.length - 1];
				if (Math.hypot(p.x - tail.x, p.z - tail.z) > 0.06) {
					grip.stroke.push({ x: p.x, z: p.z });
					setRailStroke([...grip.stroke]);
				}
				return;
			}

			if (grip.mode === "pathPoint") {
				if (!grip.bend) return;
				// Floor only: a point's height is the scene's business, so y rides
				// through untouched. The pull is snapped like every board move.
				const dx = Math.round((p.x - grip.pressed.x) / 0.05) * 0.05;
				const dz = Math.round((p.z - grip.pressed.z) / 0.05) * 0.05;
				const moved = grip.bend.startControls.map((entry, i) => {
					const weight = grip.bend.weights[i];
					return weight > 0
						? { ...entry, x: THREE.MathUtils.clamp(entry.x + dx * weight, -ROOM_LIMIT, ROOM_LIMIT), z: THREE.MathUtils.clamp(entry.z + dz * weight, -ROOM_LIMIT, ROOM_LIMIT) }
						: entry;
				});
				latest.current.onObjectPathChange?.({ points: moved });
				return;
			}

			if (grip.mode === "turn") {
				const dx = p.x - grip.origin.x;
				const dz = p.z - grip.origin.z;
				// Right on the pivot there is no direction to read, and atan2 of a
				// near-zero vector snaps wildly. Hold the last angle instead.
				if (Math.hypot(dx, dz) < 6 * planPixel(planCamRef.current, host)) return;
				const yaw = yawToward(dx, dz);
				if (grip.id === "cam") {
					// a manual aim; the operator has decided to point off-subject
					look.current.yaw = yaw;
					latest.current.onCameraChange?.();
					return;
				}
				// 5° detents, because actors are blocked to clean angles
				const deg = wrapDeg(Math.round((yaw * 180) / Math.PI / 5) * 5);
				if (grip.origin.objectId) latest.current.onMoveSceneObject?.(grip.origin.objectId, { rot: wrapDeg(deg - grip.origin.away.rot) }, grip.token);
				else latest.current.onMoveCharacter?.(grip.origin.charId, (prev) => ({ ...prev, rot: deg }));
				return;
			}

			if (grip.id === "cam") {
				const cam = shotCamRef.current;
				if (!cam) return;
				cam.position.set(snap(p.x, ROOM_LIMIT), cam.position.y, snap(p.z, ROOM_LIMIT));
				// Sliding the camera across the floor plan must keep it pointed at the
				// cast. Without this every drag leaves the lens staring at a wall.
				const angles = aimAt(cam.position, aimTarget());
				look.current.yaw = angles.yaw;
				look.current.pitch = angles.pitch;
				latest.current.onCameraChange?.();
				return;
			}
			const next = { x: snap(p.x, ACTOR_LIMIT), z: snap(p.z, ACTOR_LIMIT) };
			if (grip.origin.objectId) latest.current.onMoveSceneObject?.(grip.origin.objectId, {
				x: snap(p.x - grip.origin.away.x, ROOM_LIMIT),
				z: snap(p.z - grip.origin.away.z, ROOM_LIMIT),
			}, grip.token);
			else latest.current.onMoveCharacter?.(grip.origin.charId, (prev) => ({ ...prev, ...next }));
		};

		// Teardown-only close: null the drag ref and reset the drag visuals.
		// Never closes the transaction — used by the store's cancel (which is
		// forbidden from calling the end prop back, plan §6.2) as well as the
		// producer's own close paths.
		const teardownDrag = (grip) => {
			if (!grip || dragRef.current !== grip) return;
			dragRef.current = null;
			setDrag(null);
			host.style.cursor = "default";
		};

		// pointerup, pointercancel, window blur and unmount all COMMIT: the
		// travel already applied is real work the user can see, so it becomes
		// one undo entry rather than being silently reverted (plan §6.3).
		// Escape is the only gesture that rolls back.
		const closeDrag = (commit) => {
			const grip = dragRef.current;
			if (!grip) return;
			if (grip.mode === "rail" || grip.mode === "path") {
				// commit hands the raw stroke to the app (which simplifies and
				// splines it); Escape throws the stroke away
				const tool = grip.mode;
				teardownDrag(grip);
				setRailStroke(null);
				if (commit && grip.stroke.length >= 2) {
					if (tool === "rail") latest.current.onRailStroke?.(grip.stroke);
					else latest.current.onPathStroke?.(grip.stroke);
				}
				return;
			}
			if (grip.mode === "pathPoint") {
				teardownDrag(grip);
				latest.current.onObjectPathGestureEnd?.(commit);
				return;
			}
			const token = grip.token;
			teardownDrag(grip);
			if (commit && grip.id === "cam") latest.current.onCameraChange?.();
			if (token != null) latest.current.onObjectMoveEnd?.(token, { commit });
		};

		const onUp = () => closeDrag(true);

		const onCancel = () => closeDrag(true);

		const onBlur = () => closeDrag(true);

		// Double-click the route to drop a point mid-path — the same gesture the
		// 3D scene uses, offered here because this is the board the route was
		// drawn on, so this is where a hand goes looking for it.
		const onDouble = (event) => {
			const route = latest.current.objectPath;
			if (!route || route.points?.length < 2) return;
			if (latest.current.railDraw || latest.current.pathDraw) return;
			const p = toFloor(event);
			if (!p) return;
			const fractions = pathMarkFractions(route);
			if (fractions.length >= MAX_PATH_MARKS) return;
			const best = nearestPathFraction(route, (point) => ({ x: point.x, y: point.z }), p.x, p.z);
			// Near the line, and not on top of a mark that is already there.
			if (!best || best.d > pathGrab()) return;
			if (fractions.some((entry) => Math.abs(entry - best.t) < MARK_GAP + 0.01)) return;
			event.preventDefault();
			event.stopPropagation();
			latest.current.onObjectPathMarkInsert?.(best.t);
		};

		const onEscape = (event) => {
			if (event.key !== "Escape") return;
			if (!dragRef.current) return;
			// Capture-phase stopPropagation keeps the same press from also
			// reaching App's Escape-clears-selection handler (plan §7).
			event.stopPropagation();
			closeDrag(false);
		};

		host.addEventListener("pointerdown", onDown);
		host.addEventListener("dblclick", onDouble);
		host.addEventListener("pointermove", onHover);
		host.addEventListener("pointerleave", onLeave);
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
		window.addEventListener("pointercancel", onCancel);
		window.addEventListener("blur", onBlur);
		window.addEventListener("keydown", onEscape, true);
		return () => {
			host.removeEventListener("pointerdown", onDown);
			host.removeEventListener("dblclick", onDouble);
			host.removeEventListener("pointermove", onHover);
			host.removeEventListener("pointerleave", onLeave);
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			window.removeEventListener("pointercancel", onCancel);
			window.removeEventListener("blur", onBlur);
			window.removeEventListener("keydown", onEscape, true);
			closeDrag(true);
		};
	}, [hostRef, planCamRef, shotCamRef, tools, look, isPanMove]);

	const board = { planCamRef, hostRef };
	const picked = drawnObjects.find((object) => object.id === selectedSceneObjectId);
	const state = (id) => ({ near: nearId === id, dragging: drag?.id === id && drag.mode === "move", turning: drag?.id === id && drag.mode === "turn" });

	return (
		<group ref={rootRef}>
			<group ref={camPos}>
				<group ref={camRot}>
					<CameraMark board={board} color={cameraSelected || drag?.id === "cam" ? SELECTED_COLOR : CAMERA_COLOR} sides={pictureSides(fovDeg, shotAspect, shotShiftX)} {...state("cam")} />
				</group>
			</group>

			{characters.map((entry, listIndex) => {
				if (entry.hidden) return null;
				const puckId = listIndex === 0 ? "a" : listIndex === 1 ? "b" : `char:${entry.id}`;
				const color = listIndex === 0 ? SUBJECT_ONE_COLOR : SUBJECT_TWO_COLOR;
				return (
					<group key={entry.id} position={[entry.x, 0, entry.z]} userData={{ characterPuck: entry.id }}>
						{/* The character's own mesh is in the picture; this is who they are and which way they face. */}
						<CastMark board={board} color={color} number={characters.length > 1 ? listIndex + 1 : null} yaw={(entry.rot * Math.PI) / 180} tracked={listIndex === 0} {...state(puckId)} />
					</group>
				);
			})}

			{picked && <PickedFootprint object={picked} board={board} turning={drag?.id === `object:${picked.id}` && drag.mode === "turn"} />}

			{waypoints.length > 0 && <WaypointPath board={board} waypoints={waypoints} start={pathStart ?? characters[0] ?? { x: 0, z: 0 }} />}
			{(railDraw || cameraRailPoints) && <SubjectMovementGuide board={board} labels={railDraw} track={subjectTrack} />}
			{cameraRailPoints && cameraRailPoints.length > 1 && <CameraRailLine board={board} points={cameraRailPoints} />}
			{railStroke && railStroke.length > 1 && <CameraRailLine board={board} points={railStroke} live />}
			{/* The selected object's travel path, drawn in its own colour so a
			    prop's route never reads as the camera's rail. */}
			{objectPath && objectPath.points?.length > 1 && <ObjectPathLine board={board} path={objectPath} selectedIndex={objectPathSelectedIndex} hoverIndex={hoverMark} lit={hoverLine} />}
			{/* Where the light stands. Not draggable here: the 3D view owns that gesture; this is a readout. */}
			{keyLight && <SunMark board={board} color={LIGHT_COLOR} position={[keyLight.x, 0.05, keyLight.z]} />}
		</group>
	);
}
