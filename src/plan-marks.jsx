// The Top-View's marks (planview.jsx): small dots on a map. Each keeps its size on the screen at any zoom, in the
// board's own pixels, and stands on a soft shadow instead of an outline, so it reads over a dark deck and a white floor
// alike. Things of the set are drawn at their real size and in their own colours by the scene itself.
import { useMemo, useRef } from "react";
import { useFrame } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import { planPixel } from "./plan-view.js";
import { Text } from "./scene-node/viewport-label.jsx";

const INK = "#0d0d0d";
/** From a mark's middle to its turning knob, and how near a press has to be to either, in pixels. */
export const HANDLE_PX = 24, GRAB_PX = 12, HANDLE_GRAB_PX = 9;
const flat = { transparent: true, depthTest: false, depthWrite: false, toneMapped: false };
const DOWN = [-Math.PI / 2, 0, 0];
const at = new THREE.Vector3();

/** A disc of radius 1 or a slice of it, white and fading from the middle out: `alpha` at the middle, 0 at the rim. */
function fading(from, to, alpha, power, segments = 40) {
	const rings = 12, positions = [], colors = [], index = [];
	for (let r = 0; r <= rings; r++) for (let s = 0; s <= segments; s++) {
		const angle = from + ((to - from) * s) / segments, radius = r / rings;
		positions.push(Math.sin(angle) * radius, 0, Math.cos(angle) * radius);
		colors.push(1, 1, 1, alpha * (1 - radius) ** power);
		if (r === rings || s === segments) continue;
		const a = r * (segments + 1) + s, b = a + segments + 1;
		index.push(a, b, a + 1, a + 1, b, b + 1);
	}
	const shape = new THREE.BufferGeometry();
	shape.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
	shape.setAttribute("color", new THREE.Float32BufferAttribute(colors, 4));
	return shape.setIndex(index);
}
const GLOW = fading(0, Math.PI * 2, 1, 1.6);

/** One unit in here is one pixel of the board. */
function Pixels({ board, children, ...props }) {
	const ref = useRef(null);
	useFrame(() => {
		const unit = planPixel(board.planCamRef.current, board.hostRef.current);
		if (unit && ref.current) ref.current.scale.setScalar(unit);
	});
	return <group {...props}><group ref={ref}>{children}</group></group>;
}

function Glow({ r, color = INK, opacity = 0.7, order }) {
	return <mesh geometry={GLOW} scale={r} renderOrder={order}><meshBasicMaterial {...flat} color={color} opacity={opacity} vertexColors side={THREE.DoubleSide} /></mesh>;
}

function Disc({ r, color, order, z = 0, opacity = 1, shadow = true }) {
	return (
		<group position={[0, 0, z]}>
			{shadow && <Glow r={r * 1.5 + 3} opacity={0.75 * opacity} order={order} />}
			<mesh rotation={DOWN} renderOrder={order}><circleGeometry args={[r, 40]} /><meshBasicMaterial {...flat} color={color} opacity={opacity} /></mesh>
		</group>
	);
}

/** A filled shape of [x, z] points. */
function Plate({ points, color, order }) {
	const shape = useMemo(() => new THREE.Shape(points.map(([x, z]) => new THREE.Vector2(x, -z))), [points]);
	return <mesh rotation={DOWN} renderOrder={order}><shapeGeometry args={[shape]} /><meshBasicMaterial {...flat} color={color} /></mesh>;
}

/** Text on the board, `size` pixels high. */
export function PlanText({ board, position, z = 0, size = 10, color = "#fff", children }) {
	return (
		<Pixels board={board} position={position}>
			<Text position={[0, 0, z]} rotation={DOWN} fontSize={size} resolution={size * 3} color={color} outlineWidth={size * 0.12} outlineColor={INK} outlineOpacity={0.7} renderOrder={17} material-depthTest={false}>{children}</Text>
		</Pixels>
	);
}

/** The knob a mark is turned by: there while the pointer is near it. */
function TurnKnob({ color, reach, from, turning }) {
	return (
		<>
			<Line {...flat} points={[[0, 0, from], [0, 0, reach]]} color={color} opacity={turning ? 0.9 : 0.5} lineWidth={1} renderOrder={11} />
			<Disc r={turning ? 3.5 : 2.75} z={reach} color={color} order={11} />
		</>
	);
}

/** The knob of a picked thing of the set, a little way out of its footprint. */
export function PropKnob({ board, depth, color, turning }) {
	return <Pixels board={board} position={[0, 0, depth / 2]}><TurnKnob color={color} reach={14} from={0} turning={turning} /></Pixels>;
}

const NOSE = [[-3.6, 6.8], [0, 11], [3.6, 6.8]];
/**
 * A cast member: a dot with a small point on the side they face, numbered when there are several. The first member's
 * place on the board, in the board's pixels, is kept on its element as data-cast-at="x,y" for overlays drawn over it.
 */
export function CastMark({ board, color, number, yaw, near, dragging, turning, tracked = false }) {
	const ref = useRef(null);
	useFrame(() => {
		const cam = board.planCamRef.current, host = board.hostRef.current;
		if (!tracked || !ref.current || !cam || !host?.clientHeight) return;
		ref.current.getWorldPosition(at).project(cam);
		const spot = `${Math.round(((at.x + 1) / 2) * host.clientWidth)},${Math.round(((1 - at.y) / 2) * host.clientHeight)}`;
		if (host.getAttribute("data-cast-at") !== spot) host.setAttribute("data-cast-at", spot);
	});
	const r = dragging ? 7 : 6;
	return (
		<Pixels board={board}>
			<Glow r={15} order={13} />
			<group ref={ref} rotation={[0, yaw, 0]}>
				{(near || turning) && <TurnKnob color={color} reach={HANDLE_PX} from={12} turning={turning} />}
				<Plate points={NOSE} color="#fff" order={13} />
			</group>
			<Disc r={r + 1.5} color="#fff" order={14} shadow={false} />
			<Disc r={r} color={color} order={15} shadow={false} />
			{number !== null && <Text position={[0, 0, 0]} rotation={DOWN} fontSize={9} resolution={27} color="#fff" renderOrder={16} material-depthTest={false}>{String(number)}</Text>}
		</Pixels>
	);
}

const BODY = [[-3.5, -1], [-3.5, 7], [3.5, 7], [3.5, -1]], LENS = [[-1.2, -1], [-3.5, -4.5], [3.5, -4.5], [1.2, -1]];
const VIEW_PX = 92; // how far the shot's view is drawn before it has faded out
/** The shot camera from above, looking down its -Z, and what it sees as a light that fades with the distance: `sides`
 * are the picture's [left, right] in radians. */
export function CameraMark({ board, color, sides: [left, right], near, turning }) {
	const view = useMemo(() => fading(Math.PI - right, Math.PI + left, 0.42, 1.3), [left, right]);
	const edges = useMemo(() => [-Math.sin(left), Math.sin(right)].flatMap((x, i) => [[x * 0.09, 0, -Math.cos(i ? right : left) * 0.09], [x * 0.8, 0, -Math.cos(i ? right : left) * 0.8]]), [left, right]);
	return (
		<Pixels board={board}>
			<mesh geometry={view} scale={VIEW_PX} renderOrder={8}><meshBasicMaterial {...flat} vertexColors side={THREE.DoubleSide} /></mesh>
			<group scale={VIEW_PX}>
				<Line {...flat} points={edges} segments vertexColors={EDGE_FADE} lineWidth={1} renderOrder={9} />
			</group>
			<Glow r={14} order={11} />
			{(near || turning) && <TurnKnob color={color} reach={HANDLE_PX} from={9} turning={turning} />}
			<Plate points={LENS} color={color} order={12} />
			<Plate points={BODY} color={color} order={12} />
		</Pixels>
	);
}
const EDGE_FADE = [[1, 1, 1, 0.6], [1, 1, 1, 0], [1, 1, 1, 0.6], [1, 1, 1, 0]];

/** The key light: a warm point. Only a readout; the 3D view moves it. */
export function SunMark({ board, color, ...props }) {
	return (
		<Pixels board={board} {...props}>
			<Glow r={13} color={color} opacity={0.45} order={9} />
			<Disc r={3} color={color} order={10} shadow={false} />
		</Pixels>
	);
}

/** A stop on a path: a dot, or a numbered disc. */
export function StopMark({ board, position, color, r = 2.5, number = null, order = 12 }) {
	return (
		<Pixels board={board} position={position}>
			<Disc r={r} color={color} order={order} />
			{number !== null && <Text rotation={DOWN} position={[0, 0, 0]} fontSize={9} resolution={27} color="#fff" renderOrder={order + 1} material-depthTest={false}>{String(number)}</Text>}
		</Pixels>
	);
}

const CHEVRON = [[-3, 0, -1.5], [0, 0, 1.5], [3, 0, -1.5]];
/** Which way a route goes, at a point on it. */
export function WayMark({ board, from, to, color }) {
	return (
		<Pixels board={board} position={[(from.x + to.x) / 2, 0.05, (from.z + to.z) / 2]} rotation={[0, Math.atan2(to.x - from.x, to.z - from.z), 0]}>
			<Glow r={8} order={10} />
			<Line {...flat} points={CHEVRON} color={color} lineWidth={1.5} renderOrder={11} />
		</Pixels>
	);
}
