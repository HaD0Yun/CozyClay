// Per page load analytics helpers: the session-end id, and what the npm Studio learns from, and tells, its own
// launcher (127.0.0.1). Nothing here goes to anyone else: the launcher answers from its own update check and state file.

/** A random UUID for one page load (analytics.js makes it once, at module load), or null without a secure
 * random source. The session-end beacons carry it as session_id: the SDK's own session id outlives a reload
 * on the hosted site (it is kept in localStorage), so it named several page loads at once. */
export function randomPageId() {
	try {
		if (typeof globalThis.crypto?.randomUUID === "function") return globalThis.crypto.randomUUID();
		const bytes = globalThis.crypto.getRandomValues(new Uint8Array(16));
		bytes[6] = (bytes[6] & 0x0f) | 0x40;
		bytes[8] = (bytes[8] & 0x3f) | 0x80;
		const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
		return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
	} catch {
		return null;
	}
}

const KNOWN_STATUS = new Set(["latest", "outdated"]);
const UPDATE_STATUS_WAIT_MS = 4000;

/**
 * The launcher's update status ("latest" or "outdated") from GET /__cozyclay/update, which answers after its
 * registry check has landed; "unknown" when update checks are off, the registry never answered, or no answer
 * came within `waitMs`. The page injects the status cached at the moment it was served, which on a launch
 * whose first check is still in flight is "unknown".
 */
export async function launcherUpdateStatus({ fetchImpl = globalThis.fetch, waitMs = UPDATE_STATUS_WAIT_MS } = {}) {
	if (typeof fetchImpl !== "function") return "unknown";
	let timer = null;
	const late = new Promise((resolve) => { timer = setTimeout(() => resolve("unknown"), waitMs); });
	const asked = (async () => {
		try {
			const response = await fetchImpl("/__cozyclay/update", { method: "GET", cache: "no-store", credentials: "same-origin" });
			if (!response?.ok) return "unknown";
			const body = await response.json();
			return body?.enabled === true && KNOWN_STATUS.has(body.status) ? body.status : "unknown";
		} catch {
			return "unknown";
		}
	})();
	try {
		return await Promise.race([asked, late]);
	} finally {
		clearTimeout(timer);
	}
}

const FIRST_LAUNCH_CONFIRM_PATH = "/__cozyclay/first-launch";

/** Tell the launcher this page sent install:first_launch, so it stops offering it. A lost answer only means
 * the next launch offers it again. */
export async function confirmFirstLaunch({ fetchImpl = globalThis.fetch } = {}) {
	try {
		const response = await fetchImpl(FIRST_LAUNCH_CONFIRM_PATH, { method: "POST", credentials: "same-origin" });
		return response?.ok === true;
	} catch {
		return false;
	}
}
