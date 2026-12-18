import { advancePlaybackFrame, registerPlaybackFrameApplier } from "../motion/playback-frame-store.js";

// The playhead of a playing timeline: the kernel's view poses every character at it from the document.
function createPlaybackApplier(appContext) {
	return (frame) => {
		appContext.shared.tlFrameRef.current = frame;
		appContext.shared.propFrameRef.current = frame;
		appContext.patchTimeline({ currentFrame: frame });
	};
}

export function installPlaybackApplier(...args) {
	return registerPlaybackFrameApplier(createPlaybackApplier(...args));
}

// A camera-shot preview stops at its shot's end; otherwise the playhead wraps.
export function advancePlayback(shared, steps) {
	const count = Math.max(1, Math.floor(steps));
	const previewEnd = shared.cameraPreviewEndRef.current;
	if (previewEnd != null && shared.tlFrameRef.current + count >= previewEnd) {
		shared.cameraPreviewEndRef.current = null;
		shared.setTlFrame(previewEnd);
		shared.setTlPlaying(false);
		return;
	}
	advancePlaybackFrame(shared.frameCountRef.current, count);
}
