// The session summary beacons. They bypass the SDK so they still leave while the page goes away.
// app:session_ended and app:friction_summary leave once per page load, on unload. app:session_checkpoint
// carries the same closed summary each time the page is hidden, so a page load that never unloads cleanly
// (a crash, a killed process, a sleeping laptop, a discarded tab) still reports its last known state.

// No checkpoint in the first 15 s of a page load: a tab opened in the background or closed at once is
// already counted by its page view (on npm also by app:session_started), and its summary is all zeros.
export const CHECKPOINT_MIN_AGE_MS = 15_000;
// At least 60 s between two checkpoints: the shortest duration bucket is a minute wide, so switching
// tabs back and forth faster than that only repeats one summary.
export const CHECKPOINT_GAP_MS = 60_000;
// At most 20 per page load: with the 60 s gap that covers 20 hides spread over at least 20 minutes.
export const CHECKPOINT_CAP = 20;

/** send(event, props): one beacon (a keepalive fetch without sendBeacon), false while live() says no. */
export function beaconSender({ apiHost, apiKey, live, identity, sanitize }) {
	const endpoint = `${apiHost.replace(/\/$/, "")}/e/`;
	return (event, props) => {
		if (!live()) return false;
		// The same validator as every SDK event, one request per event.
		const body = JSON.stringify({ api_key: apiKey, event, properties: { ...identity(), ...sanitize(event, props) } });
		if (typeof globalThis.navigator?.sendBeacon === "function") globalThis.navigator.sendBeacon(endpoint, new Blob([body], { type: "application/json" }));
		else void fetch(endpoint, { method: "POST", body, keepalive: true, headers: { "content-type": "application/json" } });
		return true;
	};
}

/**
 * Listens on `target` (the window). `summary()` gives the app:session_ended properties at this moment,
 * session_id included; `friction()` the friction counters without active_time. A checkpoint is sent only
 * while the document is hidden, past the first CHECKPOINT_MIN_AGE_MS, CHECKPOINT_GAP_MS after the last one,
 * when the summary differs from the last one sent, and at most CHECKPOINT_CAP times. After the page has
 * ended no checkpoint follows.
 */
export function installSessionBeacons({ target, send, summary, friction, startedAt, now = () => Date.now() }) {
	let ended = false, sent = 0, lastAt = -Infinity, lastSummary = null;
	const checkpoint = () => {
		try {
			if (ended || sent >= CHECKPOINT_CAP || globalThis.document?.visibilityState !== "hidden") return;
			const at = now();
			if (at - startedAt < CHECKPOINT_MIN_AGE_MS || at - lastAt < CHECKPOINT_GAP_MS) return;
			const props = { ...summary(), ...friction() };
			const key = JSON.stringify(props);
			if (key === lastSummary || !send("app:session_checkpoint", { ...props, checkpoint_seq: sent + 1 })) return;
			sent += 1;
			lastAt = at;
			lastSummary = key;
		} catch {
			// Checkpoint telemetry is best effort.
		}
	};
	const finish = () => {
		if (ended) return;
		ended = true;
		try {
			const props = summary();
			send("app:session_ended", props);
			send("app:friction_summary", { active_time: props.duration_bucket, ...friction() });
		} catch {
			// Unload telemetry is best effort.
		}
	};
	target.addEventListener("visibilitychange", checkpoint);
	target.addEventListener("pagehide", finish, { once: true });
	target.addEventListener("beforeunload", finish, { once: true });
}
