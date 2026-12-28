import { advancePlaybackFrame } from "../motion/playback-frame-store.js";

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
