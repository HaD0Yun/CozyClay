// The few calls of posthog-js that analytics.js makes, for the scene editor (scene/vite.config.js puts this in its
// place). One small POST per event: no autocapture, no recording, no remote configuration, no feature flags.
// It keeps the SDK's own localStorage record, so someone who visited cozyclay.org before stays the same visitor.

const SESSION_IDLE_MS = 30 * 60_000, SESSION_MAX_MS = 24 * 60 * 60_000;
// The SDK drops automated browsers too: an agent's or a test's headless page is not a visitor.
const AUTOMATED = /headless|bot\b|crawl|spider|lighthouse|playwright|puppeteer/i;

/** A UUID v7: PostHog reads a session's start time out of its id. */
function uuid7(now = Date.now()) {
	const bytes = crypto.getRandomValues(new Uint8Array(16));
	for (let i = 0; i < 6; i++) bytes[i] = Math.floor(now / 2 ** (8 * (5 - i))) & 0xff;
	bytes[6] = (bytes[6] & 0x0f) | 0x70;
	bytes[8] = (bytes[8] & 0x3f) | 0x80;
	const hex = [...bytes].map(byte => byte.toString(16).padStart(2, "0")).join("");
	return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join("-");
}

/** The browser family only, never its version. */
export function browserFamily(agent = "") {
	if (/Edg\//.test(agent)) return "Microsoft Edge";
	if (/Firefox\//.test(agent)) return "Firefox";
	if (/Chrome\//.test(agent)) return "Chrome";
	return /Safari\//.test(agent) ? "Safari" : "Other";
}

export function createTelemetryClient({ scope = globalThis, now = Date.now } = {}) {
	let options, key, record = {}, registered = {}, stopped = false;
	function store() {
		if (options.persistence !== "localStorage") return;
		try { scope.localStorage.setItem(key, JSON.stringify(record)); } catch { /* A visitor without storage is new each time. */ }
	}
	function sessionId() {
		const at = now();
		const [last = 0, id, started = 0] = Array.isArray(record.$sesid) ? record.$sesid : [];
		const live = typeof id === "string" && at - last < SESSION_IDLE_MS && at - started < SESSION_MAX_MS;
		record.$sesid = live ? [at, id, started] : [at, uuid7(at), at];
		store();
		return record.$sesid[1];
	}
	return {
		init(token, config) {
			options = { ...config, token };
			key = "ph_" + token + "_posthog";
			stopped = scope.navigator?.webdriver === true || AUTOMATED.test(scope.navigator?.userAgent ?? "")
				|| (config.persistence === "localStorage" && scope.navigator?.doNotTrack === "1"); // what cozyclay.org/privacy promises
			if (config.persistence === "localStorage") {
				try {
					const saved = JSON.parse(scope.localStorage.getItem(key));
					if (saved && typeof saved === "object" && !Array.isArray(saved)) record = saved;
				} catch { /* An unreadable record starts over. */ }
			}
			if (typeof record.distinct_id !== "string" || !record.distinct_id) {
				record.distinct_id = config.bootstrap?.distinctID ?? uuid7(now());
				record.$device_id = record.distinct_id;
			}
			store();
		},
		register(props) { registered = { ...registered, ...props }; },
		get_distinct_id: () => record.distinct_id,
		get_session_id: sessionId,
		opt_out_capturing() { stopped = true; },
		opt_in_capturing() { stopped = false; },
		has_opted_out_capturing: () => stopped,
		capture(event, props = {}) {
			if (stopped) return;
			const { location, navigator } = scope;
			const message = { event, properties: {
				...registered, ...props, distinct_id: record.distinct_id, $session_id: sessionId(), $process_person_profile: false,
				$host: location.host, $pathname: location.pathname, $current_url: location.href, $browser: browserFamily(navigator?.userAgent), $lib: "cozyclay-scene",
			} };
			const body = JSON.stringify({ api_key: options.token, ...(options.before_send?.(message) ?? message) });
			// keepalive: an event just before the page goes away still leaves.
			void scope.fetch(options.api_host.replace(/\/$/, "") + "/e/", { method: "POST", keepalive: true, credentials: "omit", headers: { "content-type": "application/json" }, body }).catch(() => {});
		},
	};
}

export default createTelemetryClient();
