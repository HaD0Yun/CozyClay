// The editor's anonymous usage events on an npm install (docs/privacy.md). The page may only talk to its own server
// (its Content-Security-Policy), so it posts each event here and this passes it on under the installation's own random
// id. The page never learns that id. Only the events and the plain short values below pass; with telemetry off nothing
// does. Never awaited by the editor, never retried.
import { readTelemetryState, markTelemetryFirstLaunch } from "./telemetry-state.mjs";

// Kept equal to EVENT_PROPERTIES (src/analytics.js) by test/verify-telemetry-relay.mjs.
export const RELAYED_EVENTS = new Set(["$pageview",
	"install:first_launch", "app:session_started", "app:session_ended", "app:session_checkpoint", "app:friction_summary",
	"app:error", "app:render_crash", "app:gl_lost", "app:gl_recovery", "device:profile", "studio:ready", "studio:refused",
	"scene:source_failed", "craft:first_edit", "edit:undone", "ui:rage_click", "ui:dead_click", "feature:used", "playback:summary",
	"project:saved", "project:opened", "project:save_failed", "project:autosave",
	"export:menu_opened", "export:attempt_started", "export:attempt_succeeded", "export:attempt_failed", "export:attempt_cancelled",
	"export:saved", "export:video_succeeded", "export:blocking_frame_succeeded",
	"help:shortcuts_opened", "search:no_results", "activation:completed"]);
const MAX_BODY = 8 * 1024, MAX_PROPERTIES = 40, MAX_EVENTS = 2000;
const SESSION = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const BROWSERS = new Set(["Chrome", "Microsoft Edge", "Firefox", "Safari", "Other"]);
const OS = { darwin: "macos", win32: "windows", linux: "linux" };

const plain = value => typeof value === "boolean" || Number.isFinite(value) || (typeof value === "string" && /^[\w.$[\]:-]{1,96}$/.test(value));

/** What every event of this installation carries, from the browser or from an agent's tools. */
export function installationProperties(runtime, updateStatus = "unknown") {
	return {
		distribution: "npm", app_version: runtime.appVersion ?? null, origin_kind: "local", os: OS[process.platform] ?? "unknown",
		install_kind: runtime.installKind, launch_host: runtime.launchHost ?? "none", internal_qa: runtime.internalQa === true,
		update_status: updateStatus, $process_person_profile: false,
	};
}

/** Whether this run may send at all: the signed package, telemetry on, and not a test runner of its own. */
export const maySend = (runtime, env = process.env) => runtime?.telemetryEnabled === true && Boolean(runtime.installationId)
	&& runtime.installKind !== "clone" && env.GITHUB_ACTIONS !== "true";

/** Sends one event under the installation's id. Resolves to whether it was accepted, never rejects. */
export async function sendEvent(runtime, event, properties, { fetchImpl = globalThis.fetch, timeoutMs = 5000 } = {}) {
	try {
		const response = await fetchImpl(runtime.apiHost + "/e/", { method: "POST", headers: { "content-type": "application/json" },
			body: JSON.stringify({ api_key: runtime.apiKey, event, distinct_id: runtime.installationId, properties }), signal: AbortSignal.timeout(timeoutMs) });
		return response.ok;
	} catch { return false; }
}

async function readEvent(req) {
	const chunks = [];
	let bytes = 0;
	for await (const chunk of req) {
		if ((bytes += chunk.length) > MAX_BODY) throw new Error("Event too large.");
		chunks.push(chunk);
	}
	const { event, properties = {} } = JSON.parse(Buffer.concat(chunks).toString("utf8"));
	if (!RELAYED_EVENTS.has(event) || !properties || typeof properties !== "object" || Array.isArray(properties)) throw new Error("Unknown event.");
	return { event, properties };
}

/** Handles GET /__cozyclay/analytics (whether to count, and as what) and POST /__cozyclay/e/ (one event). */
export function createTelemetryRelay({ takeRuntime, stateFile, updateStatus = () => "unknown", fetchImpl, env = process.env }) {
	let sent = 0;
	return function handle(req, res, path) {
		const reply = (status, body) => {
			res.writeHead(status, { "cache-control": "no-store", ...(body && { "content-type": "application/json; charset=utf-8" }) });
			res.end(body && JSON.stringify(body));
			return true;
		};
		const { host, origin } = req.headers;
		const site = req.headers["sec-fetch-site"];
		if (path === "/__cozyclay/analytics") {
			if (req.method !== "GET" || (origin && origin !== "http://" + host) || (site && site !== "same-origin")) return reply(403);
			const runtime = takeRuntime();
			if (!maySend(runtime, env)) return reply(200, { distribution: "npm", telemetryEnabled: false });
			return reply(200, { distribution: "npm", telemetryEnabled: true, relay: true, apiHost: "/__cozyclay", appVersion: runtime.appVersion,
				installKind: runtime.installKind, launchHost: runtime.launchHost, internalQa: runtime.internalQa,
				firstLaunch: runtime.firstLaunch, firstLaunchHeardFrom: runtime.firstLaunchHeardFrom });
		}
		if (path !== "/__cozyclay/e/") return false;
		if (req.method !== "POST" || origin !== "http://" + host || (site && site !== "same-origin")) return reply(403);
		readEvent(req).then(async ({ event, properties }) => {
			reply(204);
			const runtime = takeRuntime();
			if (!maySend(runtime, env) || ++sent > MAX_EVENTS) return;
			// $-names are PostHog's own: the few the page may set are checked, the rest are written here.
			const own = Object.entries(properties).filter(([name, value]) => /^[a-z][a-z0-9_]{0,47}$/.test(name) && name !== "distinct_id" && plain(value)).slice(0, MAX_PROPERTIES);
			const accepted = await sendEvent(runtime, event, {
				...Object.fromEntries(own), ...installationProperties(runtime, updateStatus()),
				$host: host, $pathname: "/scene/", $current_url: "http://" + host + "/scene/", $lib: "cozyclay-scene",
				...(SESSION.test(properties.$session_id) && { $session_id: properties.$session_id }),
				...(BROWSERS.has(properties.$browser) && { $browser: properties.$browser }),
			}, { fetchImpl });
			if (accepted && event === "install:first_launch" && !readTelemetryState(stateFile).firstLaunchedAt) {
				try { markTelemetryFirstLaunch(stateFile); } catch { /* A read-only home says it once more next time. */ }
			}
		}).catch(() => { if (!res.headersSent) reply(400); });
		return true;
	};
}
