// This copy of CozyClay: where it is, what it is, and the one launch event it may send (docs/privacy.md).
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { officialPackageCheck } from "./package-signature.mjs";
import { sendCliLaunch, takeRuntimeTelemetryConfig } from "./telemetry-state.mjs";
import { readUpdateStatus, updateChecksOn } from "./update-check.mjs";
import { launchHostOf, telemetryKindOf } from "./update-kind.mjs";

export const PKG_ROOT = resolve(fileURLToPath(new URL("..", import.meta.url)));
// Source archives also lack a package signature. Keep them offline even without Git metadata.
export const SOURCE_CHECKOUT = existsSync(join(PKG_ROOT, ".git")) || existsSync(join(PKG_ROOT, "src/scene-node/main.jsx"));
let metadata = {};
try {
	metadata = JSON.parse(readFileSync(join(PKG_ROOT, "package.json"), "utf8"));
} catch {
	// An unreadable package is handled by the existing missing-build checks.
}
// Read on every launch, so it must not be able to take the launcher down:
// the version is cosmetic here, and "0.0.0" just suppresses a bogus notice.
export const VERSION = typeof metadata.version === "string" ? metadata.version : "0.0.0";
// Only the signed npm package sends anything; a source checkout or a repackaged copy is off (docs/privacy.md).
export const OFFICIAL_PACKAGE = officialPackageCheck(PKG_ROOT, { sourceCheckout: SOURCE_CHECKOUT, metadata });
// The telemetry kind {npx, global, clone}; the update instruction uses the finer kind and the host (bin/update-kind.mjs).
export const INSTALL_KIND = telemetryKindOf(PKG_ROOT, process.env, SOURCE_CHECKOUT);
export const LAUNCH_HOST = launchHostOf(process.argv.slice(2), process.env);
export const STATE_DIR = join(process.env.XDG_CONFIG_HOME || join(homedir(), ".config"), "cozyclay");
export const STATE_FILE = join(STATE_DIR, "state.json");

// launch_host: read from this launch's own --via and COZYCLAY_DESKTOP, not from the first launch's stored source.
export const takeRuntime = () => takeRuntimeTelemetryConfig(STATE_FILE, { appVersion: VERSION, officialPackage: OFFICIAL_PACKAGE, installKind: INSTALL_KIND, launchHost: LAUNCH_HOST });

/** What an editor page and an agent's tools of this copy are counted with (bin/telemetry-relay.mjs, bin/agent-usage.mjs). */
export const TELEMETRY = { takeRuntime, stateFile: STATE_FILE, updateStatus: () => (updateChecksOn(true, process.env, STATE_DIR) ? readUpdateStatus(VERSION, STATE_DIR) : "unknown") };

/** Reports the first page this run serves. `entry` is what served it: "studio", "serve" or "mcp". */
export const reportLaunch = (entry, updateChecks = updateChecksOn(true, process.env, STATE_DIR)) => () => {
	const runtime = { ...takeRuntime(), entry, updateStatus: updateChecks ? readUpdateStatus(VERSION, STATE_DIR) : "unknown" };
	void sendCliLaunch(runtime, { stateFile: STATE_FILE });
};
