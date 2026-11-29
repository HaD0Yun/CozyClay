// The pixel size each export writes for a stage's output aspect (stage.shotAspect, the same setting
// the viewport's frame guide and the shot camera use). The exporters ask here (App's exportRequest),
// and so does the Export menu's size line, so the size shown is the size written.
import { SHOT_ASPECT_PRESETS } from "./stage-startup-defaults.js";
import { blurmoveRefSize } from "./blurmove-ref.js";

/** The frame an export of `kind` writes when it names no size of its own: the AI video reference is
 * BLURMOVE.baseWidth wide at the output's ratio, every other kind is the stage output itself. */
export const exportOutput = (kind, shotOutput) => (kind === "ai_reference" ? blurmoveRefSize(shotOutput.width, shotOutput.height) : shotOutput);

/** { label, video, depth, aiReference } for `aspectKey`: the size of each of the Export menu's three kinds
 * (an unknown key reads as 16:9, as App's shotOutput does). */
export function exportFrameSizes(aspectKey) {
	const output = SHOT_ASPECT_PRESETS[aspectKey] ?? SHOT_ASPECT_PRESETS["16:9"];
	const size = (kind) => { const { width, height } = exportOutput(kind, output); return { width, height }; };
	return { label: output.label, video: size("video"), depth: size("depth_video"), aiReference: size("ai_reference") };
}
