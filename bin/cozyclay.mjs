#!/usr/bin/env node
// Published and source launches use the same scene server as the CLI and MCP.
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { serveScene } from "./scene/serve.mjs";
import { showsScene } from "./scene/preview.mjs";
import { INSTALL_KIND, LAUNCH_HOST, OFFICIAL_PACKAGE, PKG_ROOT, SOURCE_CHECKOUT, STATE_DIR, STATE_FILE, TELEMETRY, VERSION, reportLaunch, takeRuntime } from "./installation.mjs";
import { closeServer } from "./update-restart.mjs";
import { openBrowser } from "./open-browser.mjs";
import { maybeAskForStar } from "./star-prompt.mjs";
import { checkForUpdate, runUpdateCommand, updateChecksOn } from "./update-check.mjs";
import { launchNotice, resolveInstallKind } from "./update-kind.mjs";
import { createStudioRoutes } from "./studio-routes.mjs";
import { announceReady } from "./host-contract.mjs";
import { takeHostSecret } from "./host-secret.mjs";
import { HELP } from "./help.mjs";
import {
	setTelemetryFirstLaunchSource,
	telemetryStatusLine,
	readTelemetryState,
	setTelemetryEnabled,
	setTelemetryInternalQa,
	FIRST_LAUNCH_SOURCES,
} from "./telemetry-state.mjs";

// A host app passes --no-open, --no-star, --no-update-check, --via <v> and
// --port <n> on every launch, and an unknown option exits with the help text,
// so removing any of them breaks every installed host (bin/host-contract.mjs,
// test/verify-host-contract.mjs). A flag that is retired stays accepted as a
// no-op, the way --no-motion is below.
function parseArgs(argv) {
	const opts = { port: undefined, host: "127.0.0.1", open: true, star: true, updateCheck: true };
	for (let i = 0; i < argv.length; i += 1) {
		const arg = argv[i];
		if (arg === "--port" || arg === "-p") opts.port = Number(argv[++i]);
		else if (arg.startsWith("--port=")) opts.port = Number(arg.slice(7));
		else if (arg === "--host") opts.host = String(argv[++i]);
		else if (arg.startsWith("--host=")) opts.host = arg.slice(7);
		// Accepted for old scripts: there is no motion sidecar any more.
		else if (arg === "--no-motion") continue;
		else if (arg === "--no-open") opts.open = false;
		else if (arg === "--file") opts.file = argv[++i] ?? "";
		else if (arg.startsWith("--file=")) opts.file = arg.slice(7);
		else if (arg === "--scene-id") opts.sceneId = String(argv[++i] ?? "");
		else if (arg.startsWith("--scene-id=")) opts.sceneId = arg.slice(11);
		else if (arg === "--scene") opts.scene = String(argv[++i] ?? "");
		else if (arg.startsWith("--scene=")) opts.scene = arg.slice(8);
		else if (arg === "--no-star") opts.star = false;
		else if (arg === "--no-update-check") opts.updateCheck = false;
		else if (arg === "--via") opts.via = String(argv[++i] ?? "");
		else if (arg.startsWith("--via=")) opts.via = arg.slice(6);
		else if (arg === "--help" || arg === "-h") opts.help = true;
		else if (arg === "--version" || arg === "-v") opts.version = true;
		else {
			console.error(`cozyclay: unknown option ${arg}`);
			opts.help = true;
			opts.invalid = true;
		}
	}
	if (opts.file === "") {
		console.error("cozyclay: --file requires a trusted scene module");
		opts.invalid = opts.help = true;
	}
	// The scene of the folder the command runs in, as for cclay scene. A host app opens the example or names a file.
	const own = resolve("scene/content.js");
	if (opts.file === undefined && LAUNCH_HOST === "none" && !SOURCE_CHECKOUT && existsSync(own)) {
		opts.file = own;
		opts.found = true;
	}
	opts.port ??= opts.file ? 5196 : 5180;
	if (!Number.isInteger(opts.port) || opts.port < 1 || opts.port > 65534) {
		console.error("cozyclay: --port must be an integer in 1..65534");
		opts.help = true;
		opts.invalid = true;
	}
	// Attribution never blocks a launch: an unknown source is dropped, not an error.
	if (opts.via !== undefined) {
		const via = String(opts.via).trim().toLowerCase();
		opts.via = FIRST_LAUNCH_SOURCES.includes(via) ? via : null;
		// The store package passes --via store on every launch: a host hint, not a first-launch source.
		if (!opts.via && via !== "store") console.error(`cozyclay: ignoring --via ${via || "(empty)"}; expected one of ${FIRST_LAUNCH_SOURCES.join(", ")}`);
	}
	if (opts.host !== "127.0.0.1") {
		console.error("cozyclay: --host is restricted to 127.0.0.1");
		opts.help = true;
		opts.invalid = true;
	}
	return opts;
}

function readState() {
	try {
		return JSON.parse(readFileSync(STATE_FILE, "utf8"));
	} catch {
		return {};
	}
}

function writeState(patch) {
	try {
		mkdirSync(STATE_DIR, { recursive: true });
		const temporary = `${STATE_FILE}.${process.pid}.tmp`;
		writeFileSync(temporary, JSON.stringify({ ...readState(), ...patch }, null, "\t"), { mode: 0o600 });
		renameSync(temporary, STATE_FILE);
	} catch {
		/* a read-only home is not a reason to fail a local dev server */
	}
}

const argv = process.argv.slice(2);
if (argv[0] === "scene" || argv[0] === "mcp") {
	const { runScene } = await import("./scene/run.mjs");
	// An MCP client that starts cozyclay mcp has no second process to serve the editor.
	await runScene(argv[0] === "scene" ? argv.slice(1) : ["mcp", "--serve", ...argv.slice(1)], { reportLaunch, telemetry: TELEMETRY });
} else if (argv[0] === "live") {
	console.error("The old live hub has retired. Use cclay scene --help for file-based tools.");
	process.exitCode = 1;
} else if (argv[0] === "update") {
	// This branch bypasses parseArgs; runUpdateCommand refuses anything but one
	// known flag, so `cclay update --help` never performs a global install.
	const code = await runUpdateCommand(argv.slice(1), { currentVersion: VERSION, kind: INSTALL_KIND, stateDir: STATE_DIR });
	if (code !== null) process.exit(code);
} else if (argv[0] === "telemetry") {
	const action = argv[1] ?? "status";
	const internalAction = action === "internal" ? argv[2] : null;
	if (
		(action === "internal" && (argv.length !== 3 || !["on", "off"].includes(internalAction)))
		|| (action !== "internal" && (argv.length > 2 || !["status", "on", "off"].includes(action)))
	) {
		console.error("cozyclay: telemetry accepts status, on, off, or internal on|off");
		process.exit(1);
	}
	if (action === "on") setTelemetryEnabled(STATE_FILE, true);
	if (action === "off") setTelemetryEnabled(STATE_FILE, false);
	if (action === "internal") setTelemetryInternalQa(STATE_FILE, internalAction === "on");
	const state = readTelemetryState(STATE_FILE);
	console.log(telemetryStatusLine(state, { officialPackage: OFFICIAL_PACKAGE, sourceCheckout: SOURCE_CHECKOUT }));
	console.log(`Internal QA: ${state.internalQa ? "on" : "off"}`);
	if (action !== "status") console.log("Reload any open CozyClay studio tab to apply this setting.");
} else {

	const opts = parseArgs(argv);
	if (opts.help) {
		console.log(HELP);
		process.exit(opts.invalid ? 1 : 0);
	}
	if (opts.version) {
		console.log(VERSION);
		process.exit(0);
	}
	if (takeRuntime().firstLaunch && opts.via && !readTelemetryState(STATE_FILE).firstLaunchHeardFrom) {
		// A copied `--via` command already says where the install came from.
		setTelemetryFirstLaunchSource(STATE_FILE, opts.via);
	}
	// Fired before anything blocking and never awaited on the launch path: the
	// notice is worth a line of output, never a second of startup.
	const updateChecksEnabled = updateChecksOn(opts.updateCheck, process.env, STATE_DIR);
	const updatePending = updateChecksEnabled ? checkForUpdate(VERSION, STATE_DIR) : null;
	const example = join(PKG_ROOT, SOURCE_CHECKOUT ? "scene" : "dist/scene-node/scene", "content.js");
	const file = opts.file ? resolve(opts.file) : example;
	if (opts.scene) console.error("cozyclay: --scene is retired. Use --file to select a trusted scene module.");
	const url = "http://127.0.0.1:" + opts.port + "/scene/";
	if (opts.found) console.log("Opening the scene of this folder: " + file);
	let server;
	try {
		const hostSecret = takeHostSecret();
		const routes = createStudioRoutes({
			port: opts.port, stateFile: STATE_FILE, takeRuntime,
			update: { currentVersion: VERSION, stateDir: STATE_DIR, kind: INSTALL_KIND, host: LAUNCH_HOST, enabled: updateChecksEnabled, pkgRoot: PKG_ROOT },
			restart: { getServer: () => server, hostSecret },
		});
		server = await serveScene({
			port: opts.port, file, sceneId: (opts.file && opts.sceneId) || null, defaultScene: !opts.file, hostSecret, routes,
			onOpen: reportLaunch("studio", updateChecksEnabled), telemetry: TELEMETRY,
		});
	} catch (error) {
		// The same scene is open already, for example by the MCP server of an agent: show that editor.
		if (error.code === "EADDRINUSE" && opts.found && await showsScene({ file, port: opts.port })) {
			console.log("This scene is already open at " + url);
			if (opts.open) openBrowser(url);
			process.exit(0);
		}
		console.error("cozyclay: " + (error.code === "EADDRINUSE" ? "Port " + opts.port + " is taken. Try --port 5200." : error.message));
		process.exit(1);
	}
	for (const [signal, code] of [["SIGINT", 130], ["SIGTERM", 143]]) {
		process.once(signal, async () => { await closeServer(server); process.exit(code); });
	}
	// The ready lines are part of the host contract (bin/host-contract.mjs).
	announceReady(url, VERSION);
	// Asked once per version, before the browser opens: the question comes
	// first, and the studio opens after the answer (or the ask timeout).
	try {
		await maybeAskForStar(opts, { readState, writeState, version: VERSION });
	} catch {
		/* the question must never block the launch */
	}
	if (opts.open) openBrowser(url);
	// The instruction fits how this copy was installed and started: git pull, npx @latest, npm install -g,
	// npm update in a project, or "open it again" for an installer, desktop or store start.
	void updatePending?.then(async (latest) => {
		if (latest) console.log(launchNotice(latest, VERSION, await resolveInstallKind(PKG_ROOT), LAUNCH_HOST));
	}).catch(() => {});
}
