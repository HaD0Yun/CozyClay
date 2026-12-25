import { useEffect, useMemo } from "react";
import * as THREE from "three";
import { useThree } from "@react-three/fiber";
import { STAGE_SIZE } from "./room.jsx";
import { GRID_COLORS, GRID_COLORS_LIGHT } from "./grid-view.js";
import { WORLD } from "./world-scale.js";

/**
 * The Blender-style reference grid: one shader plane instead of a floor.
 *
 * Blender draws its grid as a viewport overlay — it is not geometry, casts
 * and receives nothing, and fades out with distance so there is no horizon
 * line. This mesh reproduces that: metre lines and ten-metre lines are drawn
 * in the fragment shader with fwidth() anti-aliasing, the X and Z axes get
 * their Blender colours, and everything dissolves radially into the
 * background long before the plane's real edge could be seen.
 *
 * The material ignores scene lighting and fog on purpose: a reference reads
 * identically under every stage light. Depth testing stays ON so props still
 * occlude the grid; depth WRITING stays off so the transparent plane can
 * never punch holes into other transparents.
 */

const GRID_VERTEX = /* glsl */ `
	varying vec3 worldPos;
	void main() {
		vec4 world = modelMatrix * vec4(position, 1.0);
		worldPos = world.xyz;
		gl_Position = projectionMatrix * viewMatrix * world;
	}
`;

const GRID_FRAGMENT = /* glsl */ `
	uniform vec3 minorColor;
	uniform vec3 majorColor;
	uniform vec3 axisXColor;
	uniform vec3 axisZColor;
	uniform float fadeDistance;
	varying vec3 worldPos;

	// distance-to-line for a 1D repeating grid, anti-aliased by fwidth
	float gridLine(vec2 coord) {
		vec2 wrapped = abs(fract(coord - 0.5) - 0.5) / fwidth(coord);
		return 1.0 - min(min(wrapped.x, wrapped.y), 1.0);
	}

	void main() {
		float minor = gridLine(worldPos.xz);
		float major = gridLine(worldPos.xz / 10.0);
		float radial = clamp(1.0 - length(worldPos.xz - cameraPosition.xz) / fadeDistance, 0.0, 1.0);

		// axis ribbons: one line-width band along x = 0 and z = 0
		float axisXBand = 1.0 - min(abs(worldPos.z) / fwidth(worldPos.z), 1.0);
		float axisZBand = 1.0 - min(abs(worldPos.x) / fwidth(worldPos.x), 1.0);

		vec3 color = minorColor;
		float alpha = minor * 0.55;
		// The line has a light side: on a floor of its own grey that is what shows.
		vec2 beside = abs((fract(worldPos.xz - 0.5) - 0.5) / fwidth(worldPos.xz) - 0.8);
		float side = (1.0 - min(min(beside.x, beside.y), 1.0)) * 0.1;
		float both = side + alpha * (1.0 - side);
		if (both > 0.0) { color = mix(minorColor, vec3(1.0), side / both); alpha = both; }
		if (major > 0.0) { color = majorColor; alpha = max(alpha, major * 0.9); }
		if (axisXBand > 0.0) { color = axisXColor; alpha = max(alpha, axisXBand); }
		if (axisZBand > 0.0) { color = axisZColor; alpha = max(alpha, axisZBand); }

		alpha *= radial;
		if (alpha <= 0.003) discard;
		gl_FragColor = vec4(color, alpha);
		#include <colorspace_fragment>
	}
`;

export function GridFloor({ layer = null, light = false }) {
	const colors = light ? GRID_COLORS_LIGHT : GRID_COLORS;
	const material = useMemo(() => new THREE.ShaderMaterial({
		vertexShader: GRID_VERTEX,
		fragmentShader: GRID_FRAGMENT,
		uniforms: {
			minorColor: { value: new THREE.Color(colors.minor) },
			majorColor: { value: new THREE.Color(colors.major) },
			axisXColor: { value: new THREE.Color(colors.axisX) },
			axisZColor: { value: new THREE.Color(colors.axisZ) },
			fadeDistance: { value: 120 },
		},
		transparent: true,
		depthWrite: false,
		// A scene's own floor lies at the same height: far from the eye the millimetre between them is less than the depth can tell.
		polygonOffset: true,
		polygonOffsetFactor: -2,
		polygonOffsetUnits: -16,
		fog: false,
	}), [colors]);
	useEffect(() => () => material.dispose(), [material]);
	return (
		<mesh
			rotation={[-Math.PI / 2, 0, 0]}
			position={[0, 0.001, 0]}
			material={material}
			// A reference overlay never joins the scene's light transport.
			receiveShadow={false}
			onUpdate={(mesh) => { if (layer !== null) mesh.layers.set(layer); }}
			name="grid-floor"
		>
			<planeGeometry args={[STAGE_SIZE, STAGE_SIZE]} />
		</mesh>
	);
}

// Seen from above every metre is the same size, and the board reaches from a table to a whole town: lines of 1, 10, 100
// and 1000 m, of which the finer ones fade as they come too close together to count.
const PLAN_GRID_FRAGMENT = /* glsl */ `
	uniform vec3 lineColor;
	uniform vec3 axisXColor;
	uniform vec3 axisZColor;
	uniform float pixelRatio;
	varying vec3 worldPos;

	float near(vec2 far) { return 1.0 - min(min(far.x, far.y), 1.0); }

	void main() {
		vec2 pixel = fwidth(worldPos.xz);
		float line = 0.0, side = 0.0, size = 1.0;
		for (int i = 0; i < 4; i++) {
			vec2 off = (fract(worldPos.xz / size - 0.5) - 0.5) * size / pixel;
			float shown = smoothstep(6.0, 20.0, size / pixel.x / pixelRatio);
			line += shown * near(abs(off));
			side += shown * near(abs(off - 1.0));
			size *= 10.0;
		}
		// A dark line with a light side, as in the 3D view: one of the two shows on any floor.
		vec2 fromAxis = abs(worldPos.zx) / pixel.yx, axis = 1.0 - min(fromAxis, 1.0);
		float clear = step(2.0, min(fromAxis.x, fromAxis.y)); // an axis stands alone
		float light = clear * min(side * 0.075, 0.2), dark = clear * min(line * 0.3, 0.6);
		float alpha = light + dark * (1.0 - light);
		vec3 color = mix(lineColor, vec3(1.0), alpha > 0.0 ? light / alpha : 0.0);
		if (axis.x > 0.0) { color = axisXColor; alpha = max(alpha, axis.x * 0.7); }
		if (axis.y > 0.0) { color = axisZColor; alpha = max(alpha, axis.y * 0.7); }
		if (alpha <= 0.003) discard;
		gl_FragColor = vec4(color, alpha);
		#include <colorspace_fragment>
	}
`;

/** The reference grid of the Top-View. */
export function PlanGrid({ layer }) {
	const pixelRatio = useThree(state => state.viewport.dpr);
	const material = useMemo(() => new THREE.ShaderMaterial({
		vertexShader: GRID_VERTEX,
		fragmentShader: PLAN_GRID_FRAGMENT,
		uniforms: {
			lineColor: { value: new THREE.Color(GRID_COLORS.minor) },
			axisXColor: { value: new THREE.Color(GRID_COLORS.axisX) },
			axisZColor: { value: new THREE.Color(GRID_COLORS.axisZ) },
			pixelRatio: { value: pixelRatio },
		},
		transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -16, fog: false,
	}), [pixelRatio]);
	useEffect(() => () => material.dispose(), [material]);
	return (
		<mesh name="grid-floor" rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.001, 0]} material={material}
			renderOrder={-2} raycast={() => {}} onUpdate={mesh => mesh.layers.set(layer)}>
			<planeGeometry args={[WORLD.position * 4, WORLD.position * 4]} />
		</mesh>
	);
}
