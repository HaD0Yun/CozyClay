// The ways on the Top-View (planview.jsx): the camera's rail, an object's route, a body's waypoints, and where everything
// else in the scene goes.
import { useMemo } from "react";
import { Line } from "@react-three/drei";
import { pathCurve, pathMarkFractions, pathPointAtFraction } from "./object-path.js";
import { StopMark, WayMark } from "./plan-marks.jsx";
import { RAIL_INK, RailStroke } from "./scene-node/rail-guide.jsx";

const WAYPOINT_COLOR = "#2c9c78";
const MOTION_COLOR = "#8db4ee"; // a way that the scene's code or a take gives, which nobody can take hold of here
const quiet = { transparent: true, depthWrite: false, depthTest: false, toneMapped: false };

/** One way as a thin line that ends in a dot, with an arrow halfway. `picked` is the way of what is selected. */
function Way({ points, board, color, picked }) {
	const middle = Math.floor((points.length - 1) / 2), last = points.at(-1);
	const stroke = useMemo(() => points.map((point) => [point.x, 0.025, point.z]), [points]);
	return (
		<group>
			<Line {...quiet} points={stroke} color={color} lineWidth={picked ? 1.75 : 1.25} opacity={picked ? 0.95 : 0.6} renderOrder={8} />
			<WayMark board={board} from={points[middle]} to={points[middle + 1]} color={color} />
			<StopMark board={board} position={[last.x, 0.035, last.z]} color={color} r={2} order={9} />
		</group>
	);
}

function RouteWay({ path, ...props }) {
	const curve = useMemo(() => pathCurve(path), [path]);
	return curve?.points.length > 1 && <Way points={curve.points} color={OBJECT_PATH_COLOR} {...props} />;
}

/** Where everything goes, below what is being worked on: `ways` are plan-paths.js's, `held` is the route drawn with its dots. */
export function MotionWays({ ways, held, board, pickedId }) {
	return ways.map(({ id, path, strokes }) => path
		? path !== held && <RouteWay key={id} path={path} board={board} picked={id === pickedId} />
		: strokes.map((points, i) => <Way key={`${id}:${i}`} points={points} board={board} color={MOTION_COLOR} picked={id === pickedId} />));
}

/**
 * A scene object's travel path on the plan board. The camera's rail is white;
 * a prop's route gets its own green so the two never read as the same
 * instruction at a glance.
 */
const OBJECT_PATH_COLOR = "#6fcf97";
const OBJECT_PATH_SELECTED_COLOR = "#ffb454";
const OBJECT_PATH_LIT_COLOR = "#d4f7e2";
export function ObjectPathLine({ path, board, selectedIndex = null, hoverIndex = null, lit = false }) {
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

export function CameraRailLine({ points, board, live = false, color = null }) {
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
export function WaypointPath({ waypoints, start, board }) {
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
