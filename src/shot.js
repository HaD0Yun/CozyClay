// The shot vocabulary the panels and prompts read, and its arithmetic answered by the kernel: the word tables stay
// here as data; the lens arithmetic is the viewport module's `shot_lens` export and deriveShot, slateLine and
// composePrompt are its `shot.*` methods (crate cc-viewport, shots.rs, over cc-view's port of this file,
// camera/shot.rs). Each export keeps the name, arguments and answer of the JS function it replaced.
import { loadViewWasm } from "./kernel/view-wasm.js";
import { shot_lens as shotLens } from "./kernel/viewport/cc_viewport.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's shot words did not load: ${error?.message ?? error}`;
}

function shotCall(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's shot words did not load");
	return kernel.view(method, params);
}

function lens(kind, value, sensorId, aspectRatio) {
	if (!kernel) throw new Error(reason ?? "the kernel's shot words did not load");
	// an id that is not a text and an aspect that is not a number take the defaults, as the JS's checks did
	return shotLens(kind, value, typeof sensorId === "string" ? sensorId : "", typeof aspectRatio === "number" ? aspectRatio : Number.NaN);
}

export const SUBJECT_HEIGHT_M = 1.8;

// Framing distance is measured to the subject's centre of mass, not to the
// midpoint of their bounding box. A camera craned to the floor is still close
// to the body it is pointing at, and only this pivot reports that honestly.
export const FRAMING_PIVOT_Y = 1.3;

// Camera gate sizes in millimetres. The keys travel on the wire: scene
// documents and the USD export store them, so renaming one needs a migration.
const sensor = (id, label, widthMm, heightMm) => Object.freeze({ id, label, widthMm, heightMm });
export const SENSOR_FORMATS = Object.freeze({
	super16: sensor("super16", "Super 16", 12.52, 7.41),
	super35: sensor("super35", "Super 35", 24.89, 18.66),
	fullFrame: sensor("fullFrame", "Full Frame", 36, 24),
	"65mm": sensor("65mm", "65mm", 52.63, 23.01),
});

export const DEFAULT_SENSOR_FORMAT = "fullFrame";
export const DEFAULT_ASPECT_RATIO = 16 / 9;

// Width over height of the delivered frame, by preset label.
export const SHOT_ASPECT_RATIOS = Object.freeze({
	"16:9": 16 / 9,
	"2.39:1": 2.39,
	"9:16": 9 / 16,
	"1:1": 1,
	"4:3": 4 / 3,
	"12:7": 12 / 7,
	// Fal H3 480P renders 832x480 (1.733:1, 2.5 % narrower than 16:9). Composing
	// the A/B reference through this ratio makes the viewport show exactly the
	// canvas the generated clip will have.
	"fal 480P": 832 / 480,
});

export function shotAspectRatio(value) {
	return Object.hasOwn(SHOT_ASPECT_RATIOS, value) ? SHOT_ASPECT_RATIOS[value] : DEFAULT_ASPECT_RATIO;
}

/** The vertical gate (mm) the output aspect leaves on the sensor: a narrow
 * output keeps the full height and crops the sides, a wide one crops top and bottom. */
export const usedSensorHeightMm = (sensorId = DEFAULT_SENSOR_FORMAT, aspectRatio = DEFAULT_ASPECT_RATIO) => lens(0, 0, sensorId, aspectRatio);

/** Focal length (mm) that gives vertical field of view `fovRad` on the used gate. */
export const fovToFocalMm = (fovRad, sensorId = DEFAULT_SENSOR_FORMAT, aspectRatio = DEFAULT_ASPECT_RATIO) => lens(1, fovRad, sensorId, aspectRatio);

/** Vertical field of view (radians) of a `mm` lens on the used gate; the inverse of fovToFocalMm. */
export const focalMmToFov = (mm, sensorId = DEFAULT_SENSOR_FORMAT, aspectRatio = DEFAULT_ASPECT_RATIO) => lens(2, mm, sensorId, aspectRatio);

// A crew does not carry a 47 mm lens. Reporting the nearest prime from a real
// set is both more honest and more useful to an image model, which has seen far
// more captions saying "35mm" than "47mm".
export const PRIME_SET = [14, 18, 24, 28, 35, 50, 85, 100, 135];

/** The prime of PRIME_SET nearest the exact focal length of `fovRad`. */
export const nearestPrime = (fovRad, sensorId = DEFAULT_SENSOR_FORMAT, aspectRatio = DEFAULT_ASPECT_RATIO) => lens(3, fovRad, sensorId, aspectRatio);

/**
 * Derive film vocabulary from raw scene geometry.
 * @param {{x:number,y:number,z:number}} cameraPos    camera world position (metres)
 * @param {{x:number,z:number,rot:number}} subject     subject ground position + facing in degrees
 * @param {number} fovRad                              vertical field of view
 * @param {number} height                              subject height in metres
 * @param {{sensorId?:string,aspectRatio?:number}} filmback  sensor id and output aspect the lens is measured on
 */
export function deriveShot(cameraPos, subject, fovRad, height = SUBJECT_HEIGHT_M, filmback = {}) {
	return shotCall("shot.derive", { cameraPos, subject, fovRad, height, filmback: filmback ?? {} });
}

/** the burned-in slate line, e.g. "MEDIUM SHOT · FRONT · EYE LEVEL · 45MM" */
export const slateLine = (shot) => shotCall("shot.slate", { shot });

// `numericLens` models respond to an explicit aperture; `audio` models accept a
// sound instruction that would be dead weight in a silent image prompt.
export const IMAGE_MODELS = [
	{ id: "nano_banana_pro", label: "Nano Banana Pro" },
	{ id: "nano_banana_2", label: "Nano Banana 2" },
	{ id: "gpt_image_2", label: "GPT Image 2" },
	{ id: "seedream_5", label: "Seedream 5.0" },
	{ id: "flux_2", label: "Flux 2", numericLens: true, flavor: "fine film grain, high micro-detail" },
];

// Video model names are prompt vocabulary for MCP/render_prompt handoff only.
// Provider credentials and in-app API generation were removed; keep this list
// free of bridge/provider metadata so it cannot be mistaken for a live adapter.
export const VIDEO_MODELS = [
	{ id: "seedance_2", label: "Seedance 2.0", flavor: "one continuous shot" },
	{ id: "kling_3", label: "Kling 3.0", flavor: "one continuous shot" },
	{ id: "veo_3_1", label: "Veo 3.1", audio: true },
	{ id: "wan_2_7", label: "Wan 2.7" },
	{ id: "hailuo", label: "Minimax Hailuo", flavor: "natural physics and subtle facial emotion" },
	{ id: "grok_1_5", label: "Grok Imagine 1.5" },
];

export const CUSTOM_MOVE = "Custom…";

export const CAMERA_MOVES = [
	"Static / locked-off",
	"Push-in (dolly in)",
	"Pull-out (dolly out)",
	"Pan left",
	"Pan right",
	"Tilt up",
	"Tilt down",
	"Tracking / follow",
	"Orbit / arc",
	"Crane up",
	"Crane down",
	"Handheld",
	"Crash zoom in",
	"Dolly-zoom (vertigo)",
	"Whip pan",
	"Aerial / drone",
	CUSTOM_MOVE,
];

/**
 * Assemble the final prompt.
 *
 * The whole trick of a blocking tool is this paragraph. The attached frame is
 * geometrically correct but visually worthless — grey clay in a grey box — so
 * the prompt has to claim the geometry and disown the appearance in the same
 * breath. Anything vaguer and the model paints grey mannequins.
 *
 * `subjects` is the cast in the order the prompt describes it: one
 * { description, posePhrase } per visible character (#1213). `aspect` is the
 * output preset key (SHOT_ASPECT_RATIOS); without one the prompt names no ratio.
 */
export const composePrompt = (args) => shotCall("shot.prompt", { args });
