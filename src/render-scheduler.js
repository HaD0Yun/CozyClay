export const RENDER_ACTIVITY_EVENT = "cozyclay-render-activity";
export const RENDER_DIRTY_EVENT = "cozyclay-render-dirty";

const defaultNow = () => (typeof performance !== "undefined" ? performance.now() : Date.now());
const defaultRequestFrame = (callback) => requestAnimationFrame(callback);
const defaultCancelFrame = (id) => cancelAnimationFrame(id);

/**
 * Coalesces dirty notifications and owns the short-lived RAF loop used while
 * the editor is being manipulated. R3F remains in demand mode for every state.
 *
 * wake schedules one render. setActive(true) keeps scheduling one invalidation
 * per display frame until it is released. The scheduler never creates an idle
 * RAF chain.
 */
export function createRenderScheduler({
	invalidate,
	now = defaultNow,
	requestFrame = defaultRequestFrame,
	cancelFrame = defaultCancelFrame,
} = {}) {
	if (typeof invalidate !== "function") throw new TypeError("render scheduler needs invalidate()");
	let active = false;
	let disposed = false;
	let pending = false;
	let raf = null;
	let tickCount = 0;
	let renderCount = 0;
	let lastRenderAt = null;
	let totalFrameMs = 0;
	let frameSamples = 0;
	let activeRenderCount = 0;
	let activeTotalFrameMs = 0;
	let activeFrameSamples = 0;
	let lastActiveRenderAt = null;
	const dirtyReasons = new Set();

	const schedule = () => {
		if (disposed || raf !== null || (!pending && !active)) return;
		raf = requestFrame(run);
	};

	function run(timestamp) {
		raf = null;
		if (disposed || (!pending && !active)) return;
		pending = false;
		dirtyReasons.clear();
		tickCount += 1;
		invalidate();
		if (active) schedule();
		return timestamp;
	}

	const wake = (reason = "dirty") => {
		if (disposed) return;
		pending = true;
		dirtyReasons.add(reason);
		schedule();
	};

	const setActive = (next, reason = "activity") => {
		const value = Boolean(next);
		if (disposed || value === active) return;
		active = value;
		if (value) wake(reason);
		else wake("activity-end");
	};

	const recordRender = (timestamp = now()) => {
		if (disposed) return;
		renderCount += 1;
		if (lastRenderAt !== null) {
			const elapsed = Math.max(0, timestamp - lastRenderAt);
			totalFrameMs += elapsed;
			frameSamples += 1;
		}
		lastRenderAt = timestamp;
		if (active) {
			activeRenderCount += 1;
			if (lastActiveRenderAt !== null) {
				const elapsed = Math.max(0, timestamp - lastActiveRenderAt);
				activeTotalFrameMs += elapsed;
				activeFrameSamples += 1;
			}
			lastActiveRenderAt = timestamp;
		} else {
			lastActiveRenderAt = null;
		}
	};

	const snapshot = () => ({
		active,
		pending,
		schedulerTicks: tickCount,
		renders: renderCount,
		averageFrameMs: frameSamples ? totalFrameMs / frameSamples : 0,
		fps: frameSamples && totalFrameMs > 0 ? (frameSamples * 1000) / totalFrameMs : 0,
		activeRenders: activeRenderCount,
		activeAverageFrameMs: activeFrameSamples ? activeTotalFrameMs / activeFrameSamples : 0,
		activeFps: activeFrameSamples && activeTotalFrameMs > 0 ? (activeFrameSamples * 1000) / activeTotalFrameMs : 0,
		idle: !active && !pending && raf === null,
		queued: raf !== null,
		dirtyReasons: [...dirtyReasons],
	});

	const dispose = () => {
		disposed = true;
		if (raf !== null) cancelFrame(raf);
		raf = null;
		pending = false;
		active = false;
		dirtyReasons.clear();
	};

	return {
		wake,
		setActive,
		recordRender,
		snapshot,
		dispose,
		get active() { return active; },
	};
}

