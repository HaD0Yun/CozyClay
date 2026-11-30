#!/usr/bin/env node
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

import {
	effectiveTelemetryEnabled,
	markTelemetryFirstLaunch,
	readTelemetryState,
	setTelemetryEnabled,
	setTelemetryInternalQa,
	takeRuntimeTelemetryConfig,
	telemetryStatusLine,
} from "../bin/telemetry-state.mjs";

const directory = mkdtempSync(join(tmpdir(), "cozyclay-telemetry-state-"));
const stateFile = join(directory, "state.json");
const installationId = "018f0d66-3a4b-7c2d-8e9f-123456789abc";
const now = "2026-08-24T14:00:00.000Z";

try {
	const initial = readTelemetryState(stateFile);
	assert.equal(initial.telemetryEnabled, true, "telemetry defaults on for the official package");
	assert.equal(initial.internalQa, false, "internal QA defaults off");
	assert.equal(initial.installationId, null, "reading status alone does not create an installation identity");

	const first = takeRuntimeTelemetryConfig(stateFile, {
		appVersion: "1.5.0", officialPackage: true,
		env: {},
		now: () => now,
		randomUUID: () => installationId,
	});
	assert.deepEqual(first, {
		distribution: "npm",
		telemetryEnabled: true,
		internalQa: false,
		installationId,
		appVersion: "1.5.0",
		apiKey: "phc_CpizzZ8VhSorSS8yEeQhdpUcvB2erp5xkCbnFD8HTJ5m",
		apiHost: "https://r.cozyclay.org",
		firstLaunch: true,
		firstLaunchHeardFrom: null,
		installKind: "npx",
		launchHost: "none",
	});
	assert.equal(JSON.parse(readFileSync(stateFile, "utf8")).installationId, installationId);
	assert.equal(
		readTelemetryState(stateFile).firstLaunchedAt,
		null,
		"starting the CLI without opening the studio does not consume first launch",
	);
	markTelemetryFirstLaunch(stateFile, () => now);

	const returning = takeRuntimeTelemetryConfig(stateFile, {
		appVersion: "1.5.0", officialPackage: true,
		env: {},
		now: () => "2026-08-25T14:00:00.000Z",
		randomUUID: () => "should-not-be-used",
	});
	assert.equal(returning.installationId, installationId, "the same device keeps one anonymous identity");
	assert.equal(returning.firstLaunch, false, "first launch is emitted exactly once");

	setTelemetryEnabled(stateFile, false);
	assert.equal(readTelemetryState(stateFile).telemetryEnabled, false);
	assert.equal(readTelemetryState(stateFile).installationId, null, "opt-out removes the anonymous device id");
	assert.equal(
		takeRuntimeTelemetryConfig(stateFile, {
			appVersion: "1.5.0", officialPackage: true,
			env: {},
			now: () => now,
			randomUUID: () => "should-not-be-used",
		}).telemetryEnabled,
		false,
	);

	setTelemetryEnabled(stateFile, true);
	setTelemetryInternalQa(stateFile, true);
	assert.equal(readTelemetryState(stateFile).internalQa, true);
	assert.equal(
		takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", officialPackage: true, env: {} }).internalQa,
		true,
		"internal QA is surfaced only after explicit opt-in",
	);
	assert.equal(
		takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", officialPackage: true, env: { DO_NOT_TRACK: "1" } }).internalQa,
		false,
		"environment opt-out wins over internal QA marking",
	);
	assert.equal(effectiveTelemetryEnabled(readTelemetryState(stateFile), { CI: "1" }), true, "CI alone no longer disables collection");
	assert.equal(effectiveTelemetryEnabled(readTelemetryState(stateFile), { DO_NOT_TRACK: "1" }), false, "DNT is respected");
	assert.equal(effectiveTelemetryEnabled(readTelemetryState(stateFile), { COZYCLAY_TELEMETRY: "0" }), false);
	assert.equal(effectiveTelemetryEnabled(readTelemetryState(stateFile), {}), true);
	const reenabled = takeRuntimeTelemetryConfig(stateFile, {
		appVersion: "1.5.0", officialPackage: true,
		env: {},
		randomUUID: () => "018f0d66-3a4b-7c2d-8e9f-aaaaaaaaaaaa",
	});
	assert.notEqual(reenabled.installationId, installationId, "reenabling telemetry creates a new anonymous identity");
	assert.equal(reenabled.firstLaunch, false, "a re-enabled installation does not offer install:first_launch again");
	const second = takeRuntimeTelemetryConfig(join(directory, "second.json"), { appVersion: "1.5.0", officialPackage: true, env: {} });
	assert.notEqual(reenabled.installationId, second.installationId, "independent state files get different identities");
	assert.equal(
		takeRuntimeTelemetryConfig(stateFile, {
			appVersion: "1.5.0", officialPackage: true,
			env: { DO_NOT_TRACK: "1" },
		}).installationId,
		null,
		"a temporary environment opt-out does not expose the stored id to the browser",
	);
	assert.equal(
		takeRuntimeTelemetryConfig(stateFile, {
			appVersion: "1.5.0",
			officialPackage: false,
			env: {},
			now: () => now,
			randomUUID: () => "should-not-be-used",
		}).telemetryEnabled,
		false,
		"a source checkout cannot capture even through the package launcher",
	);
	assert.equal(takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", env: {} }).telemetryEnabled, false,
		"the gate fails closed: a caller that does not say the package is official gets telemetry off");
	let asked = 0;
	const gate = (answer) => () => { asked += 1; return answer; };
	assert.equal(takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", officialPackage: gate(false), env: {} }).installationId, null, "an unsigned copy hands the page no id");
	assert.equal(takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", officialPackage: gate(true), env: {} }).telemetryEnabled, true);
	assert.equal(asked, 2);
	takeRuntimeTelemetryConfig(stateFile, { appVersion: "1.5.0", officialPackage: gate(true), env: { DO_NOT_TRACK: "1" } });
	assert.equal(asked, 2, "an opted-out launch never reads the package digest");
	assert.equal(telemetryStatusLine(readTelemetryState(stateFile), { officialPackage: gate(false), sourceCheckout: true, env: {} }), "Telemetry: off (source checkout)");
	assert.equal(telemetryStatusLine(readTelemetryState(stateFile), { officialPackage: gate(false), sourceCheckout: false, env: {} }), "Telemetry: off (unofficial package: digest mismatch)");
	assert.equal(telemetryStatusLine(readTelemetryState(stateFile), { officialPackage: gate(true), sourceCheckout: false, env: {} }), "Telemetry: on");
	assert.equal(telemetryStatusLine(readTelemetryState(stateFile), { officialPackage: gate(true), sourceCheckout: false, env: { COZYCLAY_TELEMETRY: "0" } }), "Telemetry: off (environment override)");

	// Opting out after an id existed writes both first-launch receipts, so the next opt-in is not a new installation.
	const optOut = join(directory, "opt-out.json");
	takeRuntimeTelemetryConfig(optOut, { appVersion: "1.5.0", officialPackage: true, env: {}, randomUUID: () => installationId });
	assert.equal(readTelemetryState(optOut).firstLaunchedAt, null, "the page never acknowledged its first launch");
	setTelemetryEnabled(optOut, false, () => now);
	assert.deepEqual([readTelemetryState(optOut).firstLaunchedAt, readTelemetryState(optOut).cliFirstLaunchSentAt], [now, now]);
	setTelemetryEnabled(optOut, true);
	const back = takeRuntimeTelemetryConfig(optOut, { appVersion: "1.5.0", officialPackage: true, env: {}, randomUUID: () => "018f0d66-3a4b-7c2d-8e9f-bbbbbbbbbbbb" });
	assert.notEqual(back.installationId, installationId, "the removed id is not kept, so opting in again mints a new one");
	assert.equal(back.firstLaunch, false, "the new id is not offered install:first_launch");
	const never = join(directory, "never.json");
	setTelemetryEnabled(never, false, () => now);
	assert.equal(readTelemetryState(never).firstLaunchedAt, null, "an opt-out before any id existed leaves the first launch to come");

	writeFileSync(stateFile, "{ broken json");
	assert.deepEqual(
		readTelemetryState(stateFile),
		{ installationId: null, telemetryEnabled: true, internalQa: false, firstLaunchedAt: null, noticeVersion: 0, firstLaunchHeardFrom: null, cliFirstLaunchSentAt: null },
		"a corrupt state file falls back to defaults instead of silently disabling telemetry",
	);
	writeFileSync(stateFile, JSON.stringify({ installationId: "person@example.com" }));
	assert.equal(readTelemetryState(stateFile).installationId, null, "a hostile state file cannot turn PII into a distinct id");
	writeFileSync(stateFile, JSON.stringify({ internalQa: "yes", telemetryEnabled: "yes" }));
	assert.deepEqual(readTelemetryState(stateFile), {
		installationId: null,
		telemetryEnabled: true,
		internalQa: false,
		firstLaunchedAt: null,
		noticeVersion: 0,
		firstLaunchHeardFrom: null,
		cliFirstLaunchSentAt: null,
	}, "malformed booleans are sanitized rather than truthy-coerced");

	const cliHome = join(directory, "xdg");
	const cli = (args) => spawnSync(process.execPath, ["bin/cozyclay.mjs", ...args], {
		cwd: new URL("..", import.meta.url),
		env: { ...process.env, XDG_CONFIG_HOME: cliHome },
		encoding: "utf8",
	});
	const internalOn = cli(["telemetry", "internal", "on"]);
	assert.equal(internalOn.status, 0, internalOn.stderr);
	const cliState = join(cliHome, "cozyclay", "state.json");
	assert.equal(readTelemetryState(cliState).internalQa, true);
	const beforeInvalid = readFileSync(cliState, "utf8");
	const invalid = cli(["telemetry", "internal", "maybe"]);
	assert.notEqual(invalid.status, 0);
	assert.equal(readFileSync(cliState, "utf8"), beforeInvalid, "invalid CLI arguments do not mutate state");
	for (const args of [["telemetry", "internal"], ["telemetry", "internal", "on", "extra"], ["telemetry", "off", "extra"]]) {
		assert.notEqual(cli(args).status, 0);
		assert.equal(readFileSync(cliState, "utf8"), beforeInvalid);
	}
	assert.equal(cli(["telemetry", "status"]).status, 0);
	assert.equal(readFileSync(cliState, "utf8"), beforeInvalid, "status is read-only");
	// This repository is a source checkout: whatever the state file says, it sends nothing (docs/privacy.md).
	const sourceStatus = spawnSync(process.execPath, ["bin/cozyclay.mjs", "telemetry", "status"], {
		cwd: new URL("..", import.meta.url), env: { ...process.env, XDG_CONFIG_HOME: cliHome, COZYCLAY_TELEMETRY: "", DO_NOT_TRACK: "" }, encoding: "utf8" });
	assert.match(sourceStatus.stdout, /^Telemetry: off \(source checkout\)$/m, sourceStatus.stdout + sourceStatus.stderr);
	assert.equal(cli(["telemetry", "off"]).status, 0);
	assert.equal(cli(["telemetry", "internal", "on"]).status, 0);
	assert.equal(readTelemetryState(cliState).telemetryEnabled, false, "internal on does not enable collection");
	assert.equal(takeRuntimeTelemetryConfig(cliState, { officialPackage: true, env: {} }).installationId, null);
	assert.equal(cli(["telemetry", "internal", "off"]).status, 0);
	assert.equal(readTelemetryState(cliState).internalQa, false);
	assert.equal(readTelemetryState(cliState).telemetryEnabled, false, "internal off preserves consent");
	assert.equal(cli(["telemetry", "on"]).status, 0);
	assert.equal(readTelemetryState(cliState).telemetryEnabled, true);
	assert.equal(readTelemetryState(cliState).installationId, null, "on creates an ID only when the app next launches");
	setTelemetryInternalQa(cliState, true);
	// officialPackage true where the environment is what turns it off: the fail-closed default must not be what passes.
	for (const options of [{ env: { COZYCLAY_TELEMETRY: "0" }, officialPackage: true }, { env: {}, officialPackage: false }, { env: {}, officialPackage: () => "yes" }]) {
		const suppressed = takeRuntimeTelemetryConfig(cliState, options);
		assert.equal(suppressed.telemetryEnabled, false);
		assert.equal(suppressed.internalQa, false);
		assert.equal(suppressed.installationId, null);
	}

	console.log("all telemetry state checks PASS");
} finally {
	rmSync(directory, { recursive: true, force: true });
}
