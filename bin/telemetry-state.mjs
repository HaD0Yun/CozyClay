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
		// The launcher's own receipt: a cli:launched with first_launch true was accepted by the analytics host.
		cliFirstLaunchSentAt: typeof value.telemetryCliFirstLaunchSentAt === "string"
			? value.telemetryCliFirstLaunchSentAt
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

// Opting out deletes the installation id; a later opt-in has to mint a new one, since keeping the old id (or anything
// derived from it) is what the user asked us not to do. What can be kept is that this installation was already counted:
// when an id existed, both first-launch receipts are written, so the new id never sends install:first_launch or
// cli:launched first_launch true and is not counted as a new installation.
export function setTelemetryEnabled(stateFile, enabled, now = () => new Date().toISOString()) {
	const existing = readTelemetryState(stateFile);
	const counted = enabled !== true && existing.installationId !== null;
	writeState(stateFile, {
		telemetryEnabled: enabled === true,
		...(enabled === true ? {} : { installationId: null }),
		...(counted && !existing.firstLaunchedAt ? { telemetryFirstLaunchedAt: now() } : {}),
		...(counted && !existing.cliFirstLaunchSentAt ? { telemetryCliFirstLaunchSentAt: now() } : {}),
	});
	return readTelemetryState(stateFile);
}

/** The `cclay telemetry status` line: on, or off with the reason (source checkout, unsigned copy, environment). */
export function telemetryStatusLine(state, { officialPackage, sourceCheckout, env = process.env }) {
	if (!effectiveTelemetryEnabled(state, env)) return `Telemetry: off${state.telemetryEnabled ? " (environment override)" : ""}`;
	if (officialPackage()) return "Telemetry: on";
	return `Telemetry: off (${sourceCheckout ? "source checkout" : "unofficial package: digest mismatch"})`;
}

export function markTelemetryFirstLaunch(stateFile, now = () => new Date().toISOString()) {
	if (readTelemetryState(stateFile).firstLaunchedAt) return;
	writeState(stateFile, { telemetryFirstLaunchedAt: now() });
}

export function setTelemetryFirstLaunchSource(stateFile, heardFrom) {
	if (!FIRST_LAUNCH_SOURCES.includes(heardFrom)) return readTelemetryState(stateFile);
	writeState(stateFile, { telemetryFirstLaunchHeardFrom: heardFrom });
	return readTelemetryState(stateFile);
}

/**
 * launch_host: what started this launch, read on every launch: "desktop" (COZYCLAY_DESKTOP=1, the desktop app, which
 * also passes --via installer), "installer" (--via installer: the macOS and Windows installers), "store" (--via store:
 * the store package), else "none". The last --via wins, as in the launcher's own parsing.
 */
export function launchHostOf({ argv = [], env = process.env } = {}) {
	if (env.COZYCLAY_DESKTOP === "1") return "desktop";
	let via = "";
	for (let i = 0; i < argv.length; i += 1) {
		if (argv[i] === "--via") via = String(argv[i + 1] ?? "");
		else if (typeof argv[i] === "string" && argv[i].startsWith("--via=")) via = argv[i].slice(6);
	}
	via = via.trim().toLowerCase();
	return via === "installer" || via === "store" ? via : "none";
}

export function takeRuntimeTelemetryConfig(
	stateFile,
	{
		appVersion,
		// true, or a function answering it (officialPackageCheck); anything else, the default included, is off.
		officialPackage = false,
		installKind = null,
		launchHost = "none",
		env = process.env,
		randomUUID = nodeRandomUUID,
	} = {},
) {
	const existing = readTelemetryState(stateFile);
	const telemetryEnabled = effectiveTelemetryEnabled(existing, env)
		&& (typeof officialPackage === "function" ? officialPackage() === true : officialPackage === true);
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
		launchHost: ["installer", "desktop", "store"].includes(launchHost) ? launchHost : "none",
	};
}

// cli:launched (#1407): one per run, sent from Node when the studio page is first served, so a launch
// whose browser blocks analytics still counts once. Same anonymous id and properties as the page;
// never awaited and never retried, and nothing at all when telemetry is off.
const OS_LABEL = { darwin: "macos", win32: "windows", linux: "linux" };
const UPDATE_STATUSES = ["latest", "outdated", "unknown"];
// What served the page: cozyclay itself, cclay scene serve, or the MCP server of a coding agent.
const LAUNCH_ENTRIES = ["studio", "serve", "mcp"];
let cliLaunchSent = false;
// Never from a source checkout (docs/privacy.md) or a GitHub Actions runner: the package process tests launch the
// official package in CI and were counted as launches (#1450).
// first_launch is true until one such event was accepted (the launcher's own receipt in `stateFile`), and never once
// the page's receipt exists: a browser that cannot acknowledge install:first_launch no longer keeps it true forever.
export function sendCliLaunch(runtime, { fetchImpl = globalThis.fetch, platform = process.platform, env = process.env, stateFile = null, now = () => new Date().toISOString() } = {}) {
	if (cliLaunchSent || !runtime?.telemetryEnabled || !runtime.installationId || typeof fetchImpl !== "function") return null;
	if (env.GITHUB_ACTIONS === "true" || runtime.installKind === "clone") return null;
	cliLaunchSent = true;
	const firstLaunch = runtime.firstLaunch === true && !(stateFile && readTelemetryState(stateFile).cliFirstLaunchSentAt);
	const properties = {
		distribution: "npm", app_version: runtime.appVersion ?? null, origin_kind: "local", os: OS_LABEL[platform] ?? "unknown",
		install_kind: runtime.installKind, launch_host: runtime.launchHost ?? "none", launch_entry: LAUNCH_ENTRIES.includes(runtime.entry) ? runtime.entry : "studio", internal_qa: runtime.internalQa === true, first_launch: firstLaunch,
		update_status: UPDATE_STATUSES.includes(runtime.updateStatus) ? runtime.updateStatus : "unknown",
		$process_person_profile: false,
	};
	const body = JSON.stringify({ api_key: runtime.apiKey, event: "cli:launched", distinct_id: runtime.installationId, properties });
	return Promise.resolve()
		.then(() => fetchImpl(`${runtime.apiHost}/e/`, { method: "POST", headers: { "content-type": "application/json" }, body, signal: AbortSignal.timeout(5000) }))
		.then((response) => {
			const accepted = response?.ok === true;
			try {
				if (accepted && firstLaunch && stateFile) writeState(stateFile, { telemetryCliFirstLaunchSentAt: now() });
			} catch {
				// a read-only home only means the next run says first_launch true once more
			}
			return accepted;
		}, () => false);
}
export function resetCliLaunchForTests() {
	cliLaunchSent = false;
}
