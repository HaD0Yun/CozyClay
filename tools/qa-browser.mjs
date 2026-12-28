#!/usr/bin/env node
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
	installSignalCleanup,
	spawnOwned,
	terminateOwned,
	waitForExit,
} from "./process-supervisor.mjs";
import { browserSession } from "./qa-browser-session.mjs";
import { acceptLeaveDialogs } from "./qa-dialog-guard.mjs";

const separator = process.argv.indexOf("--");
const command = separator >= 0 ? process.argv[separator + 1] : null;
const commandArgs = separator >= 0 ? process.argv.slice(separator + 2) : [];
if (!command) {
	console.error("usage: node tools/qa-browser.mjs -- <command> [...args]");
	process.exit(2);
}

const chromeCandidates = [
	process.env.CHROME_PATH,
	...(process.platform === "win32" ? [process.env.ProgramFiles, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA]
		.filter(Boolean).map(root => join(root, "Google", "Chrome", "Application", "chrome.exe")) : []),
	"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
	"/usr/bin/google-chrome",
	"/usr/bin/chromium",
].filter(Boolean);
const chromePath = chromeCandidates.find(existsSync);
if (!chromePath) throw new Error("Google Chrome/Chromium not found; set CHROME_PATH");
// A Linux runner has no GPU. Newer Chrome no longer falls back to software GL by itself, so
// WebGL context creation fails and the stage never mounts unless SwiftShader is asked for.
// Flags a caller passes for something else keep it; a caller that picks its own renderer replaces it.
const customFlags = String(process.env.QA_CHROME_FLAGS || process.env.CHROME_FLAGS || "").trim().split(/\s+/).filter(Boolean);
const picksRenderer = customFlags.some((flag) => /^--(use-angle|use-gl|disable-gpu|enable-unsafe-swiftshader)\b/.test(flag));
const chromeFlags = [
	...(process.platform === "linux" && !picksRenderer ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] : []),
	...customFlags,
];

let port = Number(process.env.CDP_PORT || 0);
const pageUrl = process.env.QA_URL || "http://127.0.0.1:5180/scene/";
const timeoutMs = Number(process.env.QA_CDP_TIMEOUT_MS || 30000);

const cdpUrl = () => "http://127.0.0.1:" + port + "/json/version";
if (port) try {
	await fetch(cdpUrl(), { signal: AbortSignal.timeout(1000) });
	throw new Error(`CDP port ${port} is already in use; stop the existing QA browser first`);
} catch (error) {
	if (!String(error?.message).includes("fetch failed")) throw error;
}

const profileDir = mkdtempSync(join(tmpdir(), "cozyclay-qa-"));
const children = [];
let removeSignalCleanup = () => {};
const cleanupProfile = () => rmSync(profileDir, { recursive: true, force: true });
const started = Date.now(), events = [];
let chrome, session, leaveGuard, phase = "cdp", stderr = "", cdpReady = false;
let cdpMs, runnerMs, failure;
const chromeEnv = { ...process.env };
// This throwaway profile has no credentials to unlock. Inheriting the desktop
// bus can block HTTP navigation on a locked keyring even after CDP is listening.
if (process.platform === "linux") {
	delete chromeEnv.DBUS_SESSION_BUS_ADDRESS;
	delete chromeEnv.XDG_RUNTIME_DIR;
}

try {
	chrome = spawnOwned(chromePath, [
		"--headless=new",
		`--remote-debugging-port=${port}`,
		`--user-data-dir=${profileDir}`,
		`--window-size=${process.env.QA_WINDOW || "1600,1000"}`,
		...(process.platform === "linux" ? ["--password-store=basic"] : []),
		...chromeFlags,
		// Do not begin (and then cancel) an app lifetime just to seed storage.
		"about:blank",
	], { env: chromeEnv, stdio: ["ignore", "inherit", "pipe"] });
	children.push(chrome);
	removeSignalCleanup = installSignalCleanup(() => children, cleanupProfile);

	// Chrome publishes this signal when the DevTools listener is bound. Subscribe
	// immediately; a stalled HTTP response must share the same startup deadline.
	const deadline = Date.now() + timeoutMs;
	await new Promise((resolve, reject) => {
		const timer = setTimeout(() => finish(new Error("QA browser CDP startup timed out")), timeoutMs);
		const finish = error => {
			clearTimeout(timer);
			chrome.off("exit", exited);
			chrome.off("error", failed);
			error ? reject(error) : resolve();
		};
		const exited = () => finish(new Error("QA browser exited before CDP became ready"));
		const failed = error => finish(error);
		chrome.once("exit", exited);
		chrome.once("error", failed);
		chrome.stderr.on("data", chunk => {
			process.stderr.write(chunk);
			stderr = (stderr + chunk).slice(-16000);
			const ready = /DevTools listening on ws:\/\/(?:127\.0\.0\.1|localhost|\[::1\]):(\d+)\//.exec(stderr);
			if (ready) { port = Number(ready[1]); finish(); }
		});
	});
	const response = await fetch(cdpUrl(), { signal: AbortSignal.timeout(Math.max(1, deadline - Date.now())) });
	if (!response.ok) throw new Error(`QA browser CDP readiness returned HTTP ${response.status}`);
	const version = await response.json();
	if (!version.webSocketDebuggerUrl) throw new Error("QA browser CDP readiness omitted its websocket URL");
	cdpReady = true;
	cdpMs = Date.now() - started;
	phase = "session";
	leaveGuard = await acceptLeaveDialogs(version.webSocketDebuggerUrl, timeoutMs);
	session = await browserSession(port, timeoutMs, events);

	await session.navigate(pageUrl);

	phase = "runner";
	runnerMs = Date.now() - started;
	console.log(`QA_BROWSER_READY ${JSON.stringify({ cdpMs, runnerMs })}`);
	const runner = spawnOwned(command, commandArgs, {
		env: { ...process.env, CDP_PORT: String(port) },
	});
	children.push(runner);
	const first = await Promise.race([
		waitForExit(runner).then((result) => ({ owner: "runner", ...result })),
		waitForExit(chrome).then((result) => ({ owner: "chrome", ...result })),
	]);
	if (first.owner === "chrome") await terminateOwned(runner);
	process.exitCode = first.owner === "runner" ? (first.code ?? 1) : 1;
	if (process.exitCode) failure = `${first.owner} exited: code=${first.code} signal=${first.signal}`;
} catch (error) {
	failure = error.stack ?? String(error);
	process.exitCode = 1;
} finally {
	try {
		if (failure) {
			const diagnostic = {
				phase, failure, elapsedMs: Date.now() - started,
				chrome: { pid: chrome?.pid, exitCode: chrome?.exitCode, signalCode: chrome?.signalCode, stderr },
				cdp: { url: cdpUrl(), ready: cdpReady, cdpMs, runnerMs }, events,
			};
			if (session) {
				try {
					diagnostic.document = await session.evaluate("({url:location.href,ready:document.readyState,body:document.body?.innerText.slice(0,3000),app:!!window.__cozyclay,rig:!!window.__cozyclay?.rigA})", 2000);
				} catch (error) { diagnostic.document = { error: error.message }; }
			}
			if (process.env.QA_SERVER_LOG) {
				try { diagnostic.serverLog = readFileSync(process.env.QA_SERVER_LOG, "utf8").slice(-16000); }
				catch (error) { diagnostic.serverLog = error.message; }
			}
			const out = process.env.QA_OUT ?? mkdtempSync(join(tmpdir(), "cozyclay-qa-evidence-"));
			mkdirSync(out, { recursive: true });
			writeFileSync(join(out, "qa-browser-failure.json"), JSON.stringify(diagnostic, null, 2));
			console.error(`QA_BROWSER_DIAGNOSTIC ${JSON.stringify(diagnostic)}`);
			console.error(`QA browser evidence: ${join(out, "qa-browser-failure.json")}`);
		}
	} finally {
		session?.close();
		leaveGuard?.close();
		removeSignalCleanup();
		await Promise.allSettled(children.map((child) => terminateOwned(child)));
		cleanupProfile();
		console.log(`QA_BROWSER_CLEANUP ${JSON.stringify({ pid: chrome?.pid, exitCode: chrome?.exitCode, signalCode: chrome?.signalCode, profileRemoved: !existsSync(profileDir) })}`);
	}
}
