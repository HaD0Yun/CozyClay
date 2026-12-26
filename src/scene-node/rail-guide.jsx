import { useEffect, useMemo } from "react";
import { Line } from "@react-three/drei";
import { CanvasTexture, SRGBColorSpace } from "three";

export const RAIL_INK = "#ccc";
const EDGE = "#111";
const ACTIVE = "#fff";

// A fine edge keeps the guide legible over both sky and dark geometry.
export function RailStroke({ points, plan = false, active = false, color = active ? ACTIVE : RAIL_INK }) {
	const order = plan ? 8 : 994;
	const props = { points, transparent: true, depthWrite: false, depthTest: !plan, toneMapped: false };
	return (
		<>
			<Line {...props} color={EDGE} lineWidth={plan ? 3 : active ? 3.8 : 3} opacity={plan ? 0.3 : 0.64} renderOrder={order} />
			<Line {...props} color={color} lineWidth={plan ? 1.25 : active ? 2 : 1.5} opacity={plan ? 0.85 : 0.96} renderOrder={order + 1} />
		</>
	);
}

export function RailGuide({ floor, lifted }) {
	return (
		<>
			{lifted && <Line points={floor} color={RAIL_INK} lineWidth={1} dashed dashSize={0.14} gapSize={0.12}
				transparent opacity={0.38} depthWrite={false} toneMapped={false} renderOrder={993} />}
			<RailStroke points={lifted ?? floor} />
		</>
	);
}

function pointTexture(selected, color) {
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
	disk(25, selected ? ACTIVE : color);
	if (!selected) disk(13, EDGE);
	const map = new CanvasTexture(canvas);
	map.colorSpace = SRGBColorSpace;
	return map;
}

const origin = new Float32Array([0, 0, 0]);

// Paint in screen pixels. The separate invisible sphere still owns picking.
export function RailPoint({ selected, color = RAIL_INK }) {
	const map = useMemo(() => pointTexture(selected, color), [selected, color]);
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
