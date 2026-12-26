import { memo, useLayoutEffect, useMemo, useRef } from "react";
import { Color, GreaterDepth, InstancedBufferAttribute } from "three";
import { Line } from "@react-three/drei";
import { GIZMO_LAYER } from "../dualview.jsx";
import { ropeOf } from "./stroke/stroke-shape.js";

const WIDTH = 6;

// A rope has a body: it is drawn as if it were its own thickness nearer, or the thing it lies on would cut into it. In the
// picture nothing moves, only the depth is that of a point nearer on the same line of sight.
const NEARER = "0.991";
function withBody(shader) {
	shader.vertexShader = ("attribute vec2 widths;\n" + shader.vertexShader).replace("offset *= linewidth;", "offset *= linewidth * (position.y < 0.5 ? widths.x : widths.y);").replace("#include <logdepthbuf_vertex>", `
		if (projectionMatrix[3][3] == 0.0) gl_Position.z = projectionMatrix[3][2] / ${NEARER} - projectionMatrix[2][2] * gl_Position.w;
		#include <logdepthbuf_vertex>`);
}

/** A plump line with a tip at each end: a dark edge that lifts it off the picture, its colour, and a light along its back. With the pencil in hand,
 * what lies behind a thing shows faintly `through` it. */
export const PencilRope = memo(function PencilRope({ points, color, through }) {
	const [edge, light, dim] = useMemo(() => [new Color(color).multiplyScalar(0.28), new Color(color).lerp(new Color("#fff"), 0.55), new Color(color).lerp(new Color("#555"), 0.6)], [color]);
	const cache = useRef(null);
	const line = useMemo(() => {
		const next = ropeOf(points, cache.current);
		cache.current = next;
		return next;
	}, [points]);
	const rope = useRef(null);
	useLayoutEffect(() => {
		const ends = new InstancedBufferAttribute(line.widthPairs, 2);
		for (const strand of rope.current.children) strand.geometry.setAttribute("widths", ends);
	}, [line, through]);
	const same = { points: line.points, depthWrite: false, onBeforeCompile: withBody };
	return <group ref={rope}>
		<Line {...same} color={edge} lineWidth={WIDTH + 2.5} renderOrder={20} />
		<Line {...same} color={color} lineWidth={WIDTH} renderOrder={21} />
		<Line {...same} color={light} lineWidth={WIDTH * 0.28} renderOrder={22} />
		{through && <Line {...same} color={dim} lineWidth={WIDTH * 0.6} depthFunc={GreaterDepth} layers={GIZMO_LAYER} renderOrder={19} />}
	</group>;
});
