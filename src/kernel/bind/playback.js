// Bind slot "playback" (index.js, native/kernel/PORT-BIND.md). Owner: lane bind-playback.
// The page's clock and playhead to the kernel viewport (view.tick) and its camera modes (view.mode), once per drawn
// frame of the page:
//   - playing: the page clock (performance.now) goes to view.tick, which runs the timeline's clock
//     (motion/playback-clock.js) and advances the kernel's playhead (wrap, or a camera preview's end); the cast is
//     posed and the shot rigs follow at that frame (page/slots/playback.rs);
//   - stopped: a playhead the page set (a scrub, a step, an edit) goes to view.tick as `frame`;
//   - look-through on or off goes to view.mode.
// The page's own timeline (a React panel, unchanged) still runs its clock too, so both clocks see the same reads;
// while it does, the page's playhead is the one shown: a tick whose kernel frame differs is sent again as `frame` and
// counted on `window.__cozyclayKernelPlayback.differ` (what the page and the kernel disagreed on).
// Reads the page's live state (appContext.live.state: timeline { currentFrame, fps, frameCount }, and `playing`,
// `lookThroughShot`, `cameraPreviewEnd` where the page publishes them).
export function install(ctx) {
	const live = () => ctx?.appContext?.live?.state ?? null;
	if (!ctx?.call || typeof globalThis.requestAnimationFrame !== "function") return null;
	const record = globalThis.__cozyclayKernelPlayback = { ticks: 0, differ: 0, last: null };
	let stopped = false, id = null, busy = false;
	let sentFrame = null, sentPlaying = false, sentLook = null;
	const step = async () => {
		if (stopped) return;
		id = globalThis.requestAnimationFrame(step);
		const state = live();
		if (busy || !state?.timeline) return;
		busy = true;
		try {
			const { currentFrame, fps } = state.timeline;
			const playing = Boolean(state.playing);
			const look = Boolean(state.lookThroughShot);
			if (look !== sentLook) {
				await ctx.call("view.mode", { view: ctx.view, mode: "look-through", on: look });
				sentLook = look;
			}
			const params = { view: ctx.view, clockOnly: true, now_ms: performance.now(), fps: Number.isFinite(fps) ? fps : undefined, preview_end: state.cameraPreviewEnd ?? null };
			if (playing !== sentPlaying) params.playing = playing;
			if (!playing && currentFrame !== sentFrame) params.frame = currentFrame;
			if (!("playing" in params) && !("frame" in params) && !playing) return;
			const answer = await ctx.call("view.tick", params);
			sentPlaying = playing;
			record.ticks += 1;
			record.last = answer?.frame ?? null;
			sentFrame = answer?.frame ?? sentFrame;
			if (playing && Number.isFinite(currentFrame) && answer?.frame !== currentFrame) {
				record.differ += 1;
				const again = await ctx.call("view.tick", { view: ctx.view, clockOnly: true, now_ms: performance.now(), frame: currentFrame });
				sentFrame = again?.frame ?? sentFrame;
			}
		} catch (error) {
			record.error = String(error?.message ?? error);
		} finally {
			busy = false;
		}
	};
	id = globalThis.requestAnimationFrame(step);
	return () => {
		stopped = true;
		if (id != null) globalThis.cancelAnimationFrame?.(id);
	};
}
