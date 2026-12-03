#!/usr/bin/env node
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { generateKeyPairSync, sign } from "node:crypto";
import { once } from "node:events";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer as createHttpServer } from "node:http";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { terminateOwned } from "../../tools/process-supervisor.mjs";
import { computePackageDigest } from "../../bin/package-signature.mjs";

const REPO = new URL("../..", import.meta.url);
const stateRoot = mkdtempSync(join(tmpdir(), "cozyclay-package-telemetry-"));
const packageRoot = join(stateRoot, "package");
mkdirSync(join(packageRoot, "tools"), { recursive: true });
cpSync(new URL("../../bin", import.meta.url), join(packageRoot, "bin"), { recursive: true });
cpSync(new URL("../../dist", import.meta.url), join(packageRoot, "dist"), { recursive: true });
cpSync(new URL("../../package.json", import.meta.url), join(packageRoot, "package.json"));
cpSync(new URL("../../tools/process-supervisor.mjs", import.meta.url), join(packageRoot, "tools", "process-supervisor.mjs"));

const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const publicDer = publicKey.export({ format: "der", type: "spki" }).toString("base64");
const signatureModule = join(packageRoot, "bin", "package-signature.mjs");
writeFileSync(
	signatureModule,
	readFileSync(signatureModule, "utf8").replace(
		/const PACKAGE_SIGNATURE_PUBLIC_KEY = "[^"]+";/,
		`const PACKAGE_SIGNATURE_PUBLIC_KEY = ${JSON.stringify(publicDer)};`,
	),
);
// The signed copy has telemetry on, so its launcher sends cli:launched. Its analytics host is this loopback sink: a test
// run never reaches the real host (it did, outside GitHub Actions), and what the launcher sends can be read here.
const sinkHits = [];
const sink = createHttpServer((req, res) => {
	let body = "";
	req.on("data", (chunk) => { body += chunk; });
	req.on("end", () => {
		sinkHits.push({ url: req.url, body });
		res.writeHead(200, { "content-type": "application/json" });
		res.end("{}");
	});
});
await new Promise((resolve) => sink.listen(0, "127.0.0.1", resolve));
const stateModule = join(packageRoot, "bin", "telemetry-state.mjs");
const sinkHost = `http://127.0.0.1:${sink.address().port}`;
writeFileSync(stateModule, readFileSync(stateModule, "utf8").replace(/const POSTHOG_API_HOST = "[^"]+";/, `const POSTHOG_API_HOST = ${JSON.stringify(sinkHost)};`));
assert.ok(readFileSync(stateModule, "utf8").includes(sinkHost), "the signed copy sends to the loopback sink only");
// Everything the copy's launchers sent since the last call, once `expected` requests arrived and no more followed.
async function sentToSink(expected) {
	for (let waited = 0; sinkHits.length < expected && waited < 5000; waited += 50) await new Promise((resolve) => setTimeout(resolve, 50));
	await new Promise((resolve) => setTimeout(resolve, 300));
	return sinkHits.splice(0).map(({ url, body }) => ({ url, ...JSON.parse(body) }));
}

const packageMetadata = JSON.parse(readFileSync(join(packageRoot, "package.json"), "utf8"));
const markerPayload = JSON.stringify({
	distribution: "npm",
	package: "cozyclay",
	version: packageMetadata.version,
	repository: "HaD0Yun/CozyClay",
	content_sha256: computePackageDigest(packageRoot),
});
writeFileSync(join(packageRoot, "dist", "cozyclay-package.json"), JSON.stringify({
	payload: markerPayload,
	signature: sign(null, Buffer.from(markerPayload), privateKey).toString("base64"),
}));

function freePort() {
	return new Promise((resolve, reject) => {
		const server = createServer();
		server.once("error", reject);
		server.listen(0, "127.0.0.1", () => {
			const address = server.address();
			server.close((error) => error ? reject(error) : resolve(address.port));
		});
	});
}

function outputWatcher(child) {
	let output = "";
	const waiters = [];
	const append = (chunk) => {
		output += chunk.toString();
		for (const waiter of waiters.splice(0)) waiter();
	};
	child.stdout.on("data", append);
	child.stderr.on("data", append);
	return {
		all: () => output,
		waitFor(pattern) {
			return new Promise((resolve, reject) => {
				const timeout = setTimeout(() => reject(new Error(`output did not match ${pattern}\n${output}`)), 15_000);
				const check = () => {
					const match = pattern.exec(output);
					if (!match) {
						waiters.push(check);
						return;
					}
					clearTimeout(timeout);
					resolve(match);
				};
				check();
			});
		},
	};
}

function launch(port, extraArgs = [], extraEnv = {}) {
	const child = spawn(process.execPath, [
		"bin/cozyclay.mjs",
		"--port", String(port),
		"--no-open",
		"--no-motion",
		"--no-star",
		"--no-update-check",
		...extraArgs,
	], {
		cwd: packageRoot,
		env: {
			...process.env,
			CI: "",
			// The copy can only reach the sink, so the launcher's GitHub Actions skip is lifted and cli:launched is read there too.
			GITHUB_ACTIONS: "",
			COZYCLAY_TELEMETRY: "",
			DO_NOT_TRACK: "",
			XDG_CONFIG_HOME: stateRoot,
			...extraEnv,
		},
		stdio: ["ignore", "pipe", "pipe"],
		detached: process.platform !== "win32",
	});
	return { child, output: outputWatcher(child) };
}

async function command(...args) {
	const child = spawn(process.execPath, ["bin/cozyclay.mjs", ...args], {
		cwd: packageRoot,
		env: {
			...process.env,
			CI: "",
			COZYCLAY_TELEMETRY: "",
			DO_NOT_TRACK: "",
			XDG_CONFIG_HOME: stateRoot,
		},
		stdio: ["ignore", "pipe", "pipe"],
	});
	const output = outputWatcher(child);
	const [code] = await once(child, "exit");
	return { code, output: output.all() };
}

async function sourceCommand(...args) {
	const child = spawn(process.execPath, ["bin/cozyclay.mjs", ...args], {
		cwd: REPO,
		env: {
			...process.env,
			CI: "",
			COZYCLAY_TELEMETRY: "",
			DO_NOT_TRACK: "",
			XDG_CONFIG_HOME: stateRoot,
		},
		stdio: ["ignore", "pipe", "pipe"],
	});
	const output = outputWatcher(child);
	const [code] = await once(child, "exit");
	return { code, output: output.all() };
}

try {
	// A source checkout sends nothing (docs/privacy.md). This line said "Telemetry: on" while the launcher handed every
	// clone's page a live config; the signed-package gate is back (bin/package-signature.mjs officialPackageCheck).
	const sourceStatus = await sourceCommand("telemetry", "status");
	assert.equal(sourceStatus.code, 0);
	assert.match(sourceStatus.output, /Telemetry: off \(source checkout\)/);
	const sourcePort = await freePort();
	const source = spawn(process.execPath, ["bin/cozyclay.mjs", "--port", String(sourcePort), "--no-open", "--no-star", "--no-update-check"], {
		cwd: REPO, env: { ...process.env, CI: "", COZYCLAY_TELEMETRY: "", DO_NOT_TRACK: "", XDG_CONFIG_HOME: join(stateRoot, "source"), COZYCLAY_LIVE_PORT: String(await freePort()) },
		stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32",
	});
	try {
		await outputWatcher(source).waitFor(/CozyClay is running at/);
		const sourceRuntime = JSON.parse((await (await fetch(`http://127.0.0.1:${sourcePort}/app/`)).text()).match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
		assert.equal(sourceRuntime.telemetryEnabled, false, "a source checkout hands its page no telemetry");
		assert.equal(sourceRuntime.installationId, null);
	} finally {
		await terminateOwned(source);
	}

	const osLabel = { darwin: "macos", win32: "windows", linux: "linux" }[process.platform] ?? "unknown";
	for (const [source, expected] of [["unlisted-source", null], ["installer", "installer"]]) {
		const config = join(stateRoot, source);
		// Two runs of one installation whose page never acknowledges install:first_launch (a browser that blocks analytics).
		for (const firstRun of [true, false]) {
			const fresh = launch(await freePort(), ["--via", source], { XDG_CONFIG_HOME: config });
			try {
				const ready = await fresh.output.waitFor(/CozyClay is running at (http:\/\/[^\s]+)/);
				const html = await (await fetch(new URL("/app/", ready[1]))).text();
				const runtime = JSON.parse(html.match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
				assert.equal(runtime.firstLaunch, true, "the page is offered install:first_launch until it acknowledges");
				assert.equal(runtime.firstLaunchHeardFrom, expected, `--via ${source} first-launch attribution`);
				const persisted = JSON.parse(readFileSync(join(config, "cozyclay", "state.json"), "utf8"));
				assert.equal(persisted.telemetryFirstLaunchHeardFrom ?? null, expected);
				assert.equal(fresh.output.all().includes(`ignoring --via ${source}`), expected === null);
				await fetch(new URL("/app/", ready[1]));
				// cli:launched as the launcher really sends it: once per run however often the page loads, closed values only,
				// first_launch true on the first accepted run and false from then on, without the page's acknowledgement.
				const sent = await sentToSink(1);
				assert.deepEqual(sent, [{
					url: "/e/", api_key: runtime.apiKey, event: "cli:launched", distinct_id: runtime.installationId,
					properties: {
						distribution: "npm", app_version: packageMetadata.version, origin_kind: "local", os: osLabel, install_kind: runtime.installKind,
						launch_host: expected === "installer" ? "installer" : "none", internal_qa: false, first_launch: firstRun, update_status: "unknown",
						$process_person_profile: false,
					},
				}], `cli:launched of run ${firstRun ? 1 : 2} (--via ${source})`);
			} finally {
				await terminateOwned(fresh.child);
			}
		}
	}

	const port = await freePort();
	// A copied landing command answers the first-launch source without a TTY prompt (#466).
	const first = launch(port, ["--via", "site"]);
	try {
		await first.output.waitFor(/CozyClay is running at/);
		const html = await (await fetch(`http://127.0.0.1:${port}/app/`)).text();
		const match = html.match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/);
		assert.ok(match, "the official package injects runtime telemetry configuration");
		const runtime = JSON.parse(match[1]);
		assert.equal(runtime.distribution, "npm");
		assert.equal(runtime.telemetryEnabled, true);
		assert.equal(runtime.firstLaunch, true);
		assert.equal(runtime.firstLaunchHeardFrom, "site", "--via site is recorded with the first launch");
		assert.equal(runtime.updateStatus, "unknown", "--no-update-check never claims latest or outdated");
		assert.match(runtime.installationId, /^[0-9a-f-]{36}$/);
		assert.match(html, /window\.__COZYCLAY_LIVE__ = true;/, "the served studio opts into the loopback live socket (issue #58)");

		const forged = await fetch(`http://127.0.0.1:${port}/__cozyclay/telemetry`, {
			method: "POST",
			headers: { "content-type": "application/json", origin: "https://evil.example" },
			body: JSON.stringify({ enabled: false }),
		});
		assert.equal(forged.status, 403, "a remote website cannot change loopback telemetry state");
		const originless = await fetch(`http://127.0.0.1:${port}/__cozyclay/telemetry`, {
			method: "POST",
			headers: { "content-type": "application/json" },
			body: JSON.stringify({ enabled: false }),
		});
		assert.equal(originless.status, 403, "an originless request cannot change telemetry state");
		const malformed = await fetch(`http://127.0.0.1:${port}/%ZZ`);
		assert.equal(malformed.status, 400, "malformed URL encoding cannot crash the launcher");

		// Serving the page no longer marks the first launch; the page acknowledges once it sent it (#1408).
		const reloaded = JSON.parse((await (await fetch(`http://127.0.0.1:${port}/app/`)).text()).match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
		assert.equal(reloaded.firstLaunch, true, "an unacknowledged first launch is offered again");
		const forgedAck = await fetch(`http://127.0.0.1:${port}/__cozyclay/first-launch`, { method: "POST", headers: { origin: "https://evil.example" } });
		assert.equal(forgedAck.status, 403, "a remote website cannot acknowledge the first launch");
		const ack = await fetch(`http://127.0.0.1:${port}/__cozyclay/first-launch`, { method: "POST", headers: { origin: `http://127.0.0.1:${port}` } });
		assert.equal(ack.status, 204, "the studio page acknowledges install:first_launch");

		const cliDisabled = await command("telemetry", "off");
		assert.equal(cliDisabled.code, 0);
		assert.match(cliDisabled.output, /Telemetry: off/);
		const afterCliOff = await (await fetch(`http://127.0.0.1:${port}/app/`)).text();
		const disabledRuntime = JSON.parse(afterCliOff.match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
		assert.equal(disabledRuntime.telemetryEnabled, false, "a CLI opt-out reaches the running server after reload");
		assert.equal(disabledRuntime.installationId, null, "CLI opt-out removes the anonymous installation identity");

		const cliEnabled = await command("telemetry", "on");
		assert.equal(cliEnabled.code, 0);
		const afterCliOn = await (await fetch(`http://127.0.0.1:${port}/app/`)).text();
		const enabledRuntime = JSON.parse(afterCliOn.match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
		assert.equal(enabledRuntime.telemetryEnabled, true);
		assert.notEqual(enabledRuntime.installationId, runtime.installationId, "opt-in starts with a fresh identity");
		assert.equal(enabledRuntime.firstLaunch, false, "the fresh identity is not a new installation");

		const disabled = await fetch(`http://127.0.0.1:${port}/__cozyclay/telemetry`, {
			method: "POST",
			headers: { "content-type": "application/json", origin: `http://127.0.0.1:${port}` },
			body: JSON.stringify({ enabled: false }),
		});
		assert.equal(disabled.status, 200);
		assert.equal((await disabled.json()).telemetryEnabled, false);
		await fetch(`http://127.0.0.1:${port}/app/`);
		// Five page loads, an opt-out, an opt-in with a new id and another opt-out in this run: one cli:launched, for the first id.
		const sent = await sentToSink(1);
		assert.deepEqual(sent.map((hit) => [hit.event, hit.distinct_id, hit.properties.first_launch]), [["cli:launched", runtime.installationId, true]],
			"one cli:launched per run, and none after an opt-out");
	} finally {
		await terminateOwned(first.child);
	}

	const status = await command("telemetry", "status");
	assert.equal(status.code, 0);
	assert.match(status.output, /Telemetry: off/);

	const enabled = await command("telemetry", "on");
	assert.equal(enabled.code, 0);
	assert.match(enabled.output, /Telemetry: on/);

	const secondPort = await freePort();
	// An unknown --via never blocks a launch and never rewrites the first-launch source.
	const secondLivePort = await freePort();
	const second = launch(secondPort, ["--via=private text"], { COZYCLAY_LIVE_PORT: String(secondLivePort) });
	try {
		await second.output.waitFor(/CozyClay is running at/);
		const html = await (await fetch(`http://127.0.0.1:${secondPort}/app/`)).text();
		const match = html.match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/);
		const runtime = JSON.parse(match[1]);
		assert.equal(runtime.firstLaunch, false);
		assert.equal(runtime.telemetryEnabled, true);
		assert.equal(runtime.firstLaunchHeardFrom, "site");
		assert.equal(JSON.stringify(runtime).includes("private text"), false);
		const persisted = JSON.parse(readFileSync(join(stateRoot, "cozyclay", "state.json"), "utf8"));
		assert.equal(runtime.installationId, persisted.installationId);
		// The prebuilt bundle baked its own hub port; the launcher must tell it
		// the COZYCLAY_LIVE_PORT this launch chose (#862).
		assert.match(html, new RegExp(`window\\.__COZYCLAY_LIVE_PORT__ = ${secondLivePort};`), "the served studio is told the launcher's live hub port");
		// The id made by opting in again is not a new installation for the launcher either.
		const sent = await sentToSink(1);
		assert.deepEqual(sent.map((hit) => [hit.event, hit.distinct_id, hit.properties.first_launch]), [["cli:launched", runtime.installationId, false]]);
	} finally {
		await terminateOwned(second.child);
	}

	// Opted out by the environment: the page gets no id and the launcher sends nothing.
	for (const env of [{ DO_NOT_TRACK: "1" }, { COZYCLAY_TELEMETRY: "0" }]) {
		const quiet = launch(await freePort(), [], { ...env, COZYCLAY_LIVE_PORT: String(await freePort()) });
		try {
			const ready = await quiet.output.waitFor(/CozyClay is running at (http:\/\/[^\s]+)/);
			const runtime = JSON.parse((await (await fetch(new URL("/app/", ready[1]))).text()).match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
			assert.deepEqual([runtime.telemetryEnabled, runtime.installationId], [false, null], `${Object.keys(env)[0]} turns the page off`);
			assert.deepEqual(await sentToSink(0), [], `${Object.keys(env)[0]}: the launcher sends nothing`);
		} finally {
			await terminateOwned(quiet.child);
		}
	}

	// A repackaged copy (any shipped file changed after signing) is off too: its status says so, and a launch sends nothing.
	writeFileSync(join(packageRoot, "README.md"), "a fork\n");
	assert.match((await command("telemetry", "status")).output, /Telemetry: off \(unofficial package: digest mismatch\)/);
	const forked = launch(await freePort(), [], { COZYCLAY_LIVE_PORT: String(await freePort()) });
	try {
		const ready = await forked.output.waitFor(/CozyClay is running at (http:\/\/[^\s]+)/);
		const runtime = JSON.parse((await (await fetch(new URL("/app/", ready[1]))).text()).match(/window\.__COZYCLAY_RUNTIME__ = (\{.*?\});/)[1]);
		assert.deepEqual([runtime.telemetryEnabled, runtime.installationId], [false, null], "a changed copy hands its page no telemetry");
		assert.deepEqual(await sentToSink(0), [], "a changed copy's launcher sends nothing");
	} finally {
		await terminateOwned(forked.child);
	}

	console.log("all packaged telemetry checks PASS");
} finally {
	sink.closeAllConnections();
	sink.close();
	rmSync(stateRoot, { recursive: true, force: true });
}
