// Display-space ink for the final pass. Leave unmarked paper completely
// uniform. Grain affects pencil pressure, never the fill between strokes.
export const SKETCH_INK = `
uniform float paintAmount;
float paintStep(vec2 offset, vec3 center) {
	vec3 delta = abs(texture2D(tColor, vUv + offset).rgb - center);
	return max(max(delta.r, delta.g), delta.b);
}
float sketchStroke(vec3 color, vec2 x, vec2 y, float stepBack, float normalEdge, float bend) {
	// A visor stripe or a decal can share the underlying surface's normal
	// and depth. Give high-contrast paint boundaries a lighter hairline.
	float dx = max(paintStep(x, color), paintStep(-x, color));
	float dy = max(paintStep(y, color), paintStep(-y, color));
	float reach = clamp(lineWidth, .55, 1.);
	float seam = smoothstep(.22, .60, max(dx, dy) / reach);
	// Reject gradual turns on rounded surfaces, keeping sharp creases
	// even where multisampling blends two faces equally in one pixel.
	float turn = normalEdge / reach;
	float crease = smoothstep(1.1, 3.85, turn) * max(smoothstep(.08, .6, bend / reach), smoothstep(2.4, 4.8, turn));
	float rim = smoothstep(.004, .025, stepBack / reach);
	return max(max(crease * creaseAmount, rim), seam * .72);
}
vec3 sketchInk(vec3 color, float stroke, float edge, float fade, float grain) {
	float weight = mix(.57, 1., smoothstep(.435, .71, fade));
	vec3 drawing = vec3(1. - stroke * weight * lineAmount * (.96 + .08 * grain));
	if (paintAmount == 0.) return drawing;

	// At full paint, preserve the surface's own colours and reverse
	// pencil contrast on dark cloth and hair.
	float lightness = mix(dot(color, vec3(.2126, .7152, .0722)), max(color.r, max(color.g, color.b)), .35);
	vec3 pigment = mix(mix(color, vec3(1.), .30), color * .62 + .035, smoothstep(.21, .33, lightness));
	vec3 painted = mix(color, pigment, edge * (.74 + .37 * grain) * lineAmount * fade);
	return mix(drawing, painted, paintAmount);
}
`;
