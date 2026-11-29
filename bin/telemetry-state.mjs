import { randomUUID as nodeRandomUUID } from "node:crypto";
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const POSTHOG_PROJECT_TOKEN = "phc_CpizzZ8VhSorSS8yEeQhdpUcvB2erp5xkCbnFD8HTJ5m";
// Our own relay (workers/relay, #1406). t.cozyclay.org was a CNAME to proxyhog.com, which uBlock Origin,
// Brave and common DNS blocklists drop.
const POSTHOG_API_HOST = "https://r.cozyclay.org";
// The `npx cozyclay --via <source>` values; the landing page's copy commands and installers carry
// site, playground and installer (#466). Mirrors analytics HEARD_FROM_SOURCES.
export const FIRST_LAUNCH_SOURCES = Object.freeze(["x", "hn", "reddit", "github", "friend", "other", "site", "playground", "installer"]);

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function rawState(stateFile) {
	try {
		const parsed = JSON.parse(readFileSync(stateFile, "utf8"));
		return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed : {};
	} catch (error) {
		// A corrupt file is not an opt-out: fall back to defaults (telemetry on)
		// rather than silently disabling collection forever.
		return {};
	}
}

function normalizedState(value) {
	return {
		installationId: typeof value.installationId === "string" && UUID_PATTERN.test(value.installationId)
			? value.installationId
			: null,
		telemetryEnabled: value.telemetryEnabled !== false,
		internalQa: value.internalQa === true,
		firstLaunchedAt: typeof value.telemetryFirstLaunchedAt === "string"
			? value.telemetryFirstLaunchedAt
			: null,
		noticeVersion: Number.isInteger(value.telemetryNoticeVersion)
			? value.telemetryNoticeVersion
			: 0,
		firstLaunchHeardFrom: FIRST_LAUNCH_SOURCES.includes(value.telemetryFirstLaunchHeardFrom)
			? value.telemetryFirstLaunchHeardFrom
			: null,
	};
}

function writeState(stateFile, patch) {
	const next = { ...rawState(stateFile), ...patch };
	if (typeof next.internalQa !== "boolean") next.internalQa = false;
	mkdirSync(dirname(stateFile), { recursive: true });
	const temporary = `${stateFile}.${process.pid}.tmp`;
	writeFileSync(temporary, JSON.stringify(next, null, "\t"), { mode: 0o600 });
	renameSync(temporary, stateFile);
}

function envDisablesTelemetry(env) {
	// Only explicit opt-outs count. CI heuristics silently disabled telemetry
	// in devcontainers and Docker images that set CI=true by accident.
	if (/^(1|true|yes|on)$/i.test(env.DO_NOT_TRACK ?? "")) return true;
	return /^(0|false|no|off)$/i.test(env.COZYCLAY_TELEMETRY ?? "");
}

export function readTelemetryState(stateFile) {
	return normalizedState(rawState(stateFile));
}

export function effectiveTelemetryEnabled(state, env = process.env) {
	return state.telemetryEnabled && !envDisablesTelemetry(env);
}

export function setTelemetryInternalQa(stateFile, enabled) {
	writeState(stateFile, { internalQa: enabled === true });
	return readTelemetryState(stateFile);
}

export function setTelemetryEnabled(stateFile, enabled) {
	writeState(stateFile, {
		telemetryEnabled: enabled === true,
		...(enabled === true ? {} : { installationId: null }),
	});
	return readTelemetryState(stateFile);
}

export function markTelemetryFirstLaunch(stateFile, now = () => new Date().toISOString()) {
	if (readTelemetryState(stateFile).firstLaunchedAt) return;
	writeState(stateFile, { telemetryFirstLaunchedAt: now() });
}

/**
 * POST /__cozyclay/first-launch: the Studio page says it sent install:first_launch, and only then is the
 * receipt written. Until it is, every served page is offered the event again, so a launch whose browser never
 * loaded the analytics SDK offers it on the next launch instead of losing it. True when it answered the request.
 */
export function handleFirstLaunchConfirm(req, res, url, { stateFile, port }) {
	if (url.pathname !== "/__cozyclay/first-launch") return false;
	const send = (status, body, headers = {}) => {
		res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", ...headers });
		res.end(JSON.stringify(body));
	};
	if (req.method !== "POST") return send(405, { error: "method not allowed" }, { allow: "POST" }), true;
	if (![`http://127.0.0.1:${port}`, `http://${"local" + "host"}:${port}`].includes(req.headers.origin)) return send(403, { error: "forbidden origin" }), true;
	markTelemetryFirstLaunch(stateFile);
	send(200, { firstLaunch: false });
	return true;
}

export function setTelemetryFirstLaunchSource(stateFile, heardFrom) {
	if (!FIRST_LAUNCH_SOURCES.includes(heardFrom)) return readTelemetryState(stateFile);
	writeState(stateFile, { telemetryFirstLaunchHeardFrom: heardFrom });
	return readTelemetryState(stateFile);
}

export function takeRuntimeTelemetryConfig(
	stateFile,
	{
		appVersion,
		officialPackage = true,
		installKind = null,
		env = process.env,
		randomUUID = nodeRandomUUID,
	} = {},
) {
	const existing = readTelemetryState(stateFile);
	const telemetryEnabled = officialPackage && effectiveTelemetryEnabled(existing, env);
	const internalQa = telemetryEnabled && existing.internalQa;
	let installationId = existing.installationId;
	const firstLaunch = telemetryEnabled && !existing.firstLaunchedAt;
	const patch = {};

	if (telemetryEnabled && !installationId) {
		installationId = randomUUID();
		patch.installationId = installationId;
	}
	if (Object.keys(patch).length > 0) writeState(stateFile, patch);

	return {
		distribution: "npm",
		telemetryEnabled,
		internalQa,
		installationId: telemetryEnabled ? installationId : null,
		appVersion,
		apiKey: POSTHOG_PROJECT_TOKEN,
		apiHost: POSTHOG_API_HOST,
		firstLaunch,
		firstLaunchHeardFrom: existing.firstLaunchHeardFrom,
		installKind: ["npx", "global", "clone"].includes(installKind)
			? installKind
			: env.npm_config_global === "true" || env.npm_config_global === true ? "global" : "npx",
	};
}

// cli:launched (#1407): one per run, sent from Node when the studio page is first served, so a launch
// whose browser blocks analytics still counts once. Same anonymous id and properties as the page;
// never awaited and never retried, and nothing at all when telemetry is off.
const OS_LABEL = { darwin: "macos", win32: "windows", linux: "linux" };
let cliLaunchSent = false;
export function sendCliLaunch(runtime, { fetchImpl = globalThis.fetch, platform = process.platform } = {}) {
	if (cliLaunchSent || !runtime?.telemetryEnabled || !runtime.installationId || typeof fetchImpl !== "function") return null;
	cliLaunchSent = true;
	const properties = {
		distribution: "npm", app_version: runtime.appVersion ?? null, origin_kind: "local", os: OS_LABEL[platform] ?? "unknown",
		install_kind: runtime.installKind, internal_qa: runtime.internalQa === true, first_launch: runtime.firstLaunch === true,
		$process_person_profile: false,
	};
	const body = JSON.stringify({ api_key: runtime.apiKey, event: "cli:launched", distinct_id: runtime.installationId, properties });
	return Promise.resolve()
		.then(() => fetchImpl(`${runtime.apiHost}/e/`, { method: "POST", headers: { "content-type": "application/json" }, body, signal: AbortSignal.timeout(5000) }))
		.then((response) => response.ok, () => false);
}
export function resetCliLaunchForTests() {
	cliLaunchSent = false;
}
