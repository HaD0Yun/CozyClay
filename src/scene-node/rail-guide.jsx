import { useEffect, useMemo } from "react";
import { Line } from "@react-three/drei";
import { CanvasTexture, SRGBColorSpace } from "three";
import { SCENE_NODE } from "./mode.js";

export const RAIL_INK = "#a4b8ce";
const EDGE = "#101b29";
const ACTIVE = "#dae8f7";

// A fine edge keeps the guide legible over both sky and dark geometry.
export function RailStroke({ points, plan = false, active = false }) {
	const order = plan ? 8 : 994;
	const props = { points, transparent: true, depthWrite: false, depthTest: !plan, toneMapped: false };
	return (
		<>
			<Line {...props} color={EDGE} lineWidth={active ? 3.8 : 3} opacity={0.64} renderOrder={order} />
			<Line {...props} color={active ? ACTIVE : RAIL_INK} lineWidth={active ? 2 : 1.5} opacity={0.96} renderOrder={order + 1} />
		</>
	);
}

export function RailGuide({ floor, lifted }) {
	if (!SCENE_NODE) return (
		<>
			<Line points={floor} color="#a78bfa" lineWidth={2} transparent opacity={lifted ? 0.35 : 0.8} depthWrite={false} />
			{lifted && <Line points={lifted} color="#a78bfa" lineWidth={2.5} transparent opacity={0.9} depthWrite={false} />}
		</>
	);
	return (
		<>
			{lifted && <Line points={floor} color={RAIL_INK} lineWidth={1} dashed dashSize={0.14} gapSize={0.12}
				transparent opacity={0.38} depthWrite={false} toneMapped={false} renderOrder={993} />}
			<RailStroke points={lifted ?? floor} />
		</>
	);
}

function pointTexture(selected) {
	const canvas = document.createElement("canvas");
	canvas.width = canvas.height = 64;
	const ctx = canvas.getContext("2d");
	function disk(radius, color) {
		ctx.fillStyle = color;
		ctx.beginPath();
		ctx.arc(32, 32, radius, 0, Math.PI * 2);
		ctx.fill();
	}
	disk(32, EDGE);
	disk(25, selected ? ACTIVE : RAIL_INK);
	if (!selected) disk(13, EDGE);
	const map = new CanvasTexture(canvas);
	map.colorSpace = SRGBColorSpace;
	return map;
}

const origin = new Float32Array([0, 0, 0]);

// Paint in screen pixels. The separate invisible sphere still owns picking.
export function RailPoint({ selected }) {
	const map = useMemo(() => pointTexture(selected), [selected]);
	useEffect(() => () => map.dispose(), [map]);
	return (
		<points raycast={() => {}} renderOrder={998}>
			<bufferGeometry>
				<bufferAttribute attach="attributes-position" args={[origin, 3]} />
			</bufferGeometry>
			<pointsMaterial map={map} size={selected ? 12 : 10} sizeAttenuation={false}
				transparent depthTest={false} depthWrite={false} toneMapped={false} />
		</points>
	);
}
