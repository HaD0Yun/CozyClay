/** Presentation time must not slow down when rendering delays a timer.
 * Return only newly elapsed frames; callers render the latest frame instead
 * of replaying every missed frame. A new clock is made on play/speed changes.
 */
export function createPlaybackClock(fps, speed, startMs) {
	const rate = Math.max(1, fps * speed);
	let emitted = 0;
	return (nowMs) => {
		if (!Number.isFinite(nowMs)) return 0;
		const due = Math.max(emitted, Math.floor(Math.max(0, nowMs - startMs) * rate / 1000 + 1e-8));
		const steps = due - emitted;
		emitted = due;
		return steps;
	};
}

// An integer-ms interval can fire just before a frame is due, then miss
// the deadline by a whole frame. Sample the same clock at display refresh.
export function startPlaybackClock(fps, speed, advance, display = window) {
	const elapsedFrames = createPlaybackClock(fps, speed, display.performance.now());
	let id = display.requestAnimationFrame(tick);
	function tick(time) {
		// Queue first so a synchronous stop inside advance can cancel the next tick.
		id = display.requestAnimationFrame(tick);
		const steps = elapsedFrames(time);
		if (steps) advance(steps);
	}
	return () => display.cancelAnimationFrame(id);
}
