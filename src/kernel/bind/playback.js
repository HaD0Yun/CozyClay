// The page owns elapsed time, wrapping, playback speed and preview stops. The
// session sees one frame event per change, even if a pointer event arrives
// before the next paint. A clock tick only marks a play/pause transition.
import { frameEvent } from "../view-events.js";

export function syncPlayback(state, live, call) {
	if (!live?.timeline) return state;
	const playing = Boolean(live.playing);
	const look = Boolean(live.lookThroughShot);
	if (playing !== state.playing) {
		const reply = call("view.tick", { playing, clockOnly: true, now_ms: performance.now(), fps: live.timeline.fps });
		state = { ...state, playing: reply.playing };
	}
	if (look !== state.lookThroughShot) {
		state = call("view.mode", { mode: "look-through", on: look }).state;
	}
	return state;
}

// Compare to the accepted frame so a failed delivery is retried on the next paint.
export function playheadEvents(state, frame) {
	return Number.isFinite(frame) && frame !== state.frame ? [frameEvent(frame)] : [];
}
