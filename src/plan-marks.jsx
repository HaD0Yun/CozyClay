// The Top-View's marks (planview.jsx). Each keeps its size on the screen at any zoom, in the board's own pixels, and
// has a fine dark edge, so it reads over a dark deck and a white floor alike. Things of the set are drawn at their
// real size and in their own colours by the scene itself.
import { useMemo, useRef } from "react";
import { useFrame } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { planPixel } from "./plan-view.js";
import { Text } from "./scene-node/viewport-label.jsx";

const INK = "#0d0d0d";
/** From a mark's middle to its turning handle, and how near a press has to be to either, in pixels. */
export const HANDLE_PX = 30, GRAB_PX = 14, HANDLE_GRAB_PX = 10;
const flat = { transparent: true, depthTest: false, depthWrite: false, toneMapped: false };
const DOWN = [-Math.PI / 2, 0, 0];
const at = new THREE.Vector3();

/** One unit in here is one pixel of the board. */
function Pixels({ board, children, ...props }) {
	const ref = useRef(null);
	useFrame(() => {
		const unit = planPixel(board.planCamRef.current, board.hostRef.current);
		if (unit && ref.current) ref.current.scale.setScalar(unit);
	});
	return <group {...props}><group ref={ref}>{children}</group></group>;
}

function Disc({ r, color, order, z = 0, opacity = 1, edge = 1.25 }) {
	return (
		<group position={[0, 0, z]}>
			{edge > 0 && <mesh rotation={DOWN} renderOrder={order}><ringGeometry args={[r - 0.5, r + edge, 40]} /><meshBasicMaterial {...flat} color={INK} opacity={0.8 * opacity} /></mesh>}
			<mesh rotation={DOWN} renderOrder={order}><circleGeometry args={[r, 40]} /><meshBasicMaterial {...flat} color={color} opacity={opacity} /></mesh>
		</group>
	);
}

/** A filled outline of [x, z] points. */
function Plate({ points, color, order }) {
	const shape = useMemo(() => new THREE.Shape(points.map(([x, z]) => new THREE.Vector2(x, -z))), [points]);
	const edge = useMemo(() => [...points, points[0]].map(([x, z]) => [x, 0, z]), [points]);
	return (
		<>
			<Line {...flat} points={edge} color={INK} opacity={0.8} lineWidth={2.5} renderOrder={order} />
			<mesh rotation={DOWN} renderOrder={order}><shapeGeometry args={[shape]} /><meshBasicMaterial {...flat} color={color} /></mesh>
		</>
	);
}

/** Text on the board, `size` pixels high. */
export function PlanText({ board, position, z = 0, size = 10, color = "#fff", children }) {
	return (
		<Pixels board={board} position={position}>
			<Text position={[0, 0, z]} rotation={DOWN} fontSize={size} resolution={size * 3} color={color} outlineWidth={size * 0.12} outlineColor={INK} outlineOpacity={0.9} renderOrder={17} material-depthTest={false}>{children}</Text>
		</Pixels>
	);
}

/** The small knob a mark is turned by. */
function TurnKnob({ color, reach, from, turning }) {
	return (
		<>
			<Line {...flat} points={[[0, 0, from], [0, 0, reach - 4]]} color={color} opacity={turning ? 1 : 0.55} lineWidth={1.5} renderOrder={11} />
			<Disc r={turning ? 4.5 : 3.5} z={reach} color={color} order={11} />
		</>
	);
}

/** The knob of a picked thing of the set, a little way out of its footprint. */
export function PropKnob({ board, depth, color, turning }) {
	return <Pixels board={board} position={[0, 0, depth / 2]}><TurnKnob color={color} reach={18} from={0} turning={turning} /></Pixels>;
}

const NOSE = [[-6, 6.5], [0, 16], [6, 6.5]];
/**
 * A cast member: a numbered dot with a point on the side they face. The first member's place on the board, in the
 * board's pixels, is kept on its element as data-cast-at="x,y" for overlays drawn over it.
 */
export function CastMark({ board, color, number, yaw, dragging, turning, tracked = false }) {
	const ref = useRef(null);
	useFrame(() => {
		const cam = board.planCamRef.current, host = board.hostRef.current;
		if (!tracked || !ref.current || !cam || !host?.clientHeight) return;
		ref.current.getWorldPosition(at).project(cam);
		const spot = `${Math.round(((at.x + 1) / 2) * host.clientWidth)},${Math.round(((1 - at.y) / 2) * host.clientHeight)}`;
		if (host.getAttribute("data-cast-at") !== spot) host.setAttribute("data-cast-at", spot);
	});
	return (
		<Pixels board={board}>
			<group ref={ref} rotation={[0, yaw, 0]}>
				<TurnKnob color={color} reach={HANDLE_PX} from={17} turning={turning} />
				<Plate points={NOSE} color={color} order={13} />
			</group>
			<Disc r={dragging ? 11 : 9.5} color={color} order={14} edge={0} />
			<Text position={[0, 0, 0]} rotation={DOWN} fontSize={11} resolution={33} color="#fff" renderOrder={15} material-depthTest={false}>{String(number)}</Text>
		</Pixels>
	);
}

const CAMERA = [[-5.5, -3], [-5.5, 10], [5.5, 10], [5.5, -3]], LENS = [[-2.5, -3], [-5, -8], [5, -8], [2.5, -3]];
// How far the shot's view is drawn: metres, and never less than this many pixels.
const VIEW_REACH = 6, VIEW_REACH_PX = 64;
/** The shot camera from above, looking down its -Z, with the two sides of its picture: [left, right] in radians. */
export function CameraMark({ board, color, sides: [left, right], turning }) {
	const viewRef = useRef(null);
	const corners = useMemo(() => [[-Math.sin(left), -Math.cos(left)], [Math.sin(right), -Math.cos(right)]], [left, right]);
	const shape = useMemo(() => new THREE.Shape([[0, 0], ...corners].map(([x, z]) => new THREE.Vector2(x, -z))), [corners]);
	useFrame(() => {
		const unit = planPixel(board.planCamRef.current, board.hostRef.current);
		if (unit && viewRef.current) viewRef.current.scale.setScalar(Math.max(VIEW_REACH, VIEW_REACH_PX * unit));
	});
	const edge = [corners[0], [0, 0], corners[1]].map(([x, z]) => [x, 0, z]);
	return (
		<>
			<group ref={viewRef}>
				<mesh rotation={DOWN} renderOrder={8}><shapeGeometry args={[shape]} /><meshBasicMaterial {...flat} color={color} opacity={0.13} /></mesh>
				<Line {...flat} points={edge} color={INK} opacity={0.45} lineWidth={2.6} renderOrder={8} />
				<Line {...flat} points={edge} color={color} opacity={0.85} lineWidth={1.2} renderOrder={9} />
			</group>
			<Pixels board={board}>
				<TurnKnob color={color} reach={HANDLE_PX} from={11} turning={turning} />
				<Plate points={LENS} color={color} order={12} />
				<Plate points={CAMERA} color={color} order={12} />
			</Pixels>
		</>
	);
}

const RAYS = Array.from({ length: 8 }, (_, i) => (i * Math.PI) / 4).flatMap((a) => [6.5, 9].map((r) => [Math.sin(a) * r, 0, Math.cos(a) * r]));
/** The key light: a small sun. Only a readout; the 3D view moves it. */
export function SunMark({ board, color, ...props }) {
	return (
		<Pixels board={board} {...props}>
			<Line {...flat} points={RAYS} segments color={INK} opacity={0.7} lineWidth={3} renderOrder={9} />
			<Line {...flat} points={RAYS} segments color={color} lineWidth={1.5} renderOrder={10} />
			<Disc r={4} color={color} order={10} />
		</Pixels>
	);
}

/** A stop on a path: a numbered disc, or a plain dot. */
export function StopMark({ board, position, color, r = 4, number = null, order = 12 }) {
	return (
		<Pixels board={board} position={position}>
			<Disc r={r} color={color} order={order} />
			{number !== null && <Text rotation={DOWN} position={[0, 0, 0]} fontSize={10} resolution={30} color="#fff" renderOrder={order + 1} material-depthTest={false}>{String(number)}</Text>}
		</Pixels>
	);
}

const ARROW = [[-4.5, 7], [0, 15], [4.5, 7]];
/** Where a route starts, with an arrow the way it goes. */
export function StartMark({ board, from, to, color }) {
	return (
		<Pixels board={board} position={[from.x, 0.05, from.z]}>
			<group rotation={[0, Math.atan2(to.x - from.x, to.z - from.z), 0]}><Plate points={ARROW} color={color} order={11} /></group>
			<Disc r={4.5} color={color} order={11} />
		</Pixels>
	);
}
