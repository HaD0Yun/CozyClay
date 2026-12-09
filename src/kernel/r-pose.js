// Pose mode's image (App.jsx `capturePoseImage`, shown and sent by panels/PoseImagePanel.jsx) drawn by the kernel's
// renderer (crate cc-viewport, capture.rs) on the export's WebGPU device, in place of the hidden three.js picture rig.
// The rig parked the shot camera on a framing, lifted Pose mode's working object fade, hid the editor overlays and read
// its render target back at once. The kernel draws the project document at the playhead through the same framing: the
// document holds no working fade and no editor overlay, so the still is the set as authored, as the rig drew it. A GPU
// read-back is not synchronous, so the caller awaits the picture.
// QA hook: `globalThis.__cozyclayKernelPoseImage` (`counts`: draws, failures, the time of each draw; `last`: the last
// still's record).
import { framingCamera, rowsToPng, withCapture } from "./capture-kernel.js";

/** The word Pose mode's image record carries when the kernel drew it. */
export const SIGN = "kernel-pose-image-cc-gpu";

const counts = { draws: 0, failed: 0, ms: [], last: null };
globalThis.__cozyclayKernelPoseImage = {
	SIGN,
	get counts() { return { draws: counts.draws, failed: counts.failed, ms: [...counts.ms] }; },
	get last() { return counts.last; },
};

/**
 * The shot camera parked on `framing` (camera-move.js `captureFraming`) drawn at `frame`, `output` wide and high, in the
 * page's look (`toon`), from `document` (default: the page's document now). Answers a PNG data URL.
 */
export async function drawPoseImage({ framing, frame, output, toon, far, document = null }) {
	const started = performance.now();
	try {
		const drawn = await withCapture(document, (held) => held.draw({ frame, camera: framingCamera(framing, far), width: output.width, height: output.height, toon }));
		const dataUrl = rowsToPng(drawn.data, output.width, output.height);
		counts.draws += 1;
		counts.ms.push(Math.round(performance.now() - started));
		counts.last = { ...drawn.record, sign: SIGN, drawnBy: drawn.record.sign ?? null };
		return dataUrl;
	} catch (error) {
		counts.failed += 1;
		throw error;
	}
}
