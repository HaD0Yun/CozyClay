// A cast member's mark on the Top-View board (planview.jsx): the ring on the floor around them, at its real size, and
// a dot in the middle that keeps its size on screen (about 22 px across with its halo, 36 px) at any zoom. Both draw
// over everything on the board, so a person stays easy to find over a big set's floor (a street, a sea, a building's
// roof) when a rail is drawn around them. The first cast member's place on the board, in the board's pixels, is kept
// on the board's element as data-cast-at="x,y" for overlays drawn over it (the tour's rail demonstration).
import { useRef } from "react";
import { useFrame } from "@react-three/fiber";
import * as THREE from "three";

const CAST_RING_INNER = 0.62;
const CAST_RING_OUTER = 0.8;
// the dot's discs in screen pixels: the halo, the white rim, the cast colour
const DOT = [
	{ radius: 18, white: false, opacity: 0.22, order: 13 },
	{ radius: 11, white: true, opacity: 1, order: 14 },
	{ radius: 8, white: false, opacity: 1, order: 15 },
];

const at = new THREE.Vector3();

/** One world unit per screen pixel of the board, followed every frame (the board pans and zooms on its camera). */
function CastDot({ color, planCamRef, hostRef, mark }) {
	const ref = useRef(null);
	useFrame(() => {
		const cam = planCamRef?.current, host = hostRef?.current;
		if (!ref.current || !cam?.isOrthographicCamera || !host?.clientHeight) return;
		ref.current.scale.setScalar((cam.top - cam.bottom) / cam.zoom / host.clientHeight);
		if (!mark) return;
		ref.current.getWorldPosition(at).project(cam);
		const spot = `${Math.round(((at.x + 1) / 2) * host.clientWidth)},${Math.round(((1 - at.y) / 2) * host.clientHeight)}`;
		if (host.getAttribute("data-cast-at") !== spot) host.setAttribute("data-cast-at", spot);
	});
	return (
		<group ref={ref} position={[0, 0.07, 0]}>
			{DOT.map((disc) => (
				<mesh key={disc.radius} rotation={[-Math.PI / 2, 0, 0]} renderOrder={disc.order}>
					<circleGeometry args={[disc.radius, 32]} />
					<meshBasicMaterial color={disc.white ? "#ffffff" : color} transparent opacity={disc.opacity} depthWrite={false} depthTest={false} />
				</mesh>
			))}
		</group>
	);
}

export function CastRing({ color, planCamRef, hostRef, mark = false }) {
	return (
		<>
			<mesh position={[0, 0.05, 0]} rotation={[-Math.PI / 2, 0, 0]} renderOrder={11}>
				<ringGeometry args={[CAST_RING_INNER, CAST_RING_OUTER, 40]} />
				<meshBasicMaterial color={color} transparent opacity={0.9} depthWrite={false} depthTest={false} />
			</mesh>
			<CastDot color={color} planCamRef={planCamRef} hostRef={hostRef} mark={mark} />
		</>
	);
}
