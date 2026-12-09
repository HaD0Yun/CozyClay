// Depth and normal passes for the blocking frame: the words and numbers the page shares about them.
//
// A generator handed one RGB plate has to guess the geometry behind it. A
// depth pass says how far away every pixel is, and a normal pass says which
// way its surface faces — the two conditioning images ControlNet-style tools
// ask for. Both are the SAME draw the RGB plate came from, drawn by the kernel's
// renderer (crate cc-gpu, passes.rs; the page asks through src/kernel/capture-kernel.js)
// with its pass in place of the look.

export const PASS_KINDS = Object.freeze(["depth", "normal"]);

// How far the grey ramp reaches, in metres. The shot camera's far plane sits
// at 100 m and its near plane at 0.1 m; normalising across that whole range
// would push every blocking distance a previs shot actually uses into the
// darkest few percent of the ramp. 40 m is the working depth of the stage (the
// viewport's own fog dissolves the deck by ~54 m), so the subject and the deck
// under it spread across the full range instead of collapsing to black.
export const DEPTH_RANGE_M = 40;

// How the greys are shared out over the distance. "linear": equal metres, equal greys. "inverse": by nearness (1 / d).
// "log": by ratio, so 1 m to 2 m takes as many greys as 4 m to 8 m; a previs frame holds a body two metres away and a
// horizon forty metres away, and only the ratio gives both their steps. The first two write linear light into the sRGB
// target (the stored byte is the encoded grey); "log" writes so that the stored byte is the grey itself. "ratio" is the
// same share-out written as it is, for a read-back that keeps its precision (options.precise; depth-plate.js).
/** The distance a pre-pass byte stands for, drawn with `curve` over near..far. */
export function greyDistance(grey, near, far, curve) {
	const encoded = Math.max(0, Math.min(255, grey)) / 255;
	if (curve === "log") return near * (far / near) ** (1 - encoded);
	// the capture reads an sRGB target, not the shader's linear grey (three's SRGBToLinear, ColorManagement.js)
	const linear = encoded < 0.04045 ? encoded * 0.0773993808 : (encoded * 0.9478672986 + 0.0521327014) ** 2.4;
	if (curve === "inverse") return 1 / (linear * (1 / near - 1 / far) + 1 / far);
	return near + (far - near) * (1 - linear);
}

/** The grey (0 far .. 1 near) the pass draws for distance `d` over near..far: the shader's ramp (DEPTH_RAMP) in JS.
 * greyDistance reads the distance back from the byte the target stores for it. */
export function depthGrey(d, near, far, curve = "linear") {
 if (curve === "log") return 1 - Math.max(0, Math.min(1, Math.log(Math.max(d, near) / near) / Math.log(far / near)));
	if (curve === "inverse") return Math.max(0, Math.min(1, (1 / Math.max(d, near) - 1 / far) / (1 / near - 1 / far)));
	return 1 - Math.max(0, Math.min(1, (d - near) / Math.max(far - near, 0.0001)));
}

/** File name for a downloaded pass: `blocking-frame-depth.png`. */
export function passFileName(kind) {
	if (!PASS_KINDS.includes(kind)) throw new Error(`Unknown render pass: ${kind}`);
	return `blocking-frame-${kind}.png`;
}

/** GLSL: the value the depth pass writes for view distance d on a ramp near..far (curve: 0 linear, 1 inverse, 2 log,
 * 3 ratio). */
export const DEPTH_RAMP = /* glsl */ `
float depthRamp(float d, float near, float far, float curve) {
	if (curve > 1.5) {
		float grey = 1.0 - clamp(log(max(d, near) / near) / log(far / near), 0.0, 1.0);
		return curve > 2.5 || grey <= 0.04045 ? (curve > 2.5 ? grey : grey / 12.92) : pow((grey + 0.055) / 1.055, 2.4);
	}
	if (curve > 0.5) return clamp((1.0 / max(d, near) - 1.0 / far) / (1.0 / near - 1.0 / far), 0.0, 1.0);
	return 1.0 - clamp((d - near) / max(far - near, 0.0001), 0.0, 1.0);
}
`;
