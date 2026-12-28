#!/usr/bin/env node
// The host contract (#1319, bin/host-contract.mjs): what a host app that runs
// `npx cozyclay@latest` and shows the Studio in its own window relies on. Every
// release reaches every installed host at once, so a failure here means a
// release would break hosts that already shipped.
//
// - the launch flags a host passes are all still accepted;
// - with COZYCLAY_DESKTOP=1 the JSON ready line comes before the unchanged
//   human line, and GET /__cozyclay/contract answers the same contract;
// - contract 2 replaces agent endpoints with the live scene preview.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer as createNetServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { terminateOwned } from "../tools/process-supervisor.mjs";
import { announceReady, HOST_CAPABILITIES, HOST_CONTRACT_VERSION } from "../bin/host-contract.mjs";

const scratch = mkdtempSync(join(tmpdir(), "cozyclay-host-contract-"));
const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
// The installed host's flags and its ready pattern, exactly as it uses them.
const HOST_FLAGS = ["--no-open", "--no-star", "--no-update-check", "--via", "installer"];
const LEGACY_READY = /CozyClay is running at (https?:\/\/\S+)/;

// A package root with the launcher and a stub build: the launcher serves
// only its scene build and needs no installed dependencies.
const packageRoot = join(scratch, "package");
cpSync(new URL("../bin", import.meta.url), join(packageRoot, "bin"), { recursive: true });
cpSync(new URL("../package.json", import.meta.url), join(packageRoot, "package.json"));
mkdirSync(join(packageRoot, "dist", "scene-node", "scene"), { recursive: true });
writeFileSync(join(packageRoot, "dist", "scene-node", "scene", "index.html"), "<!doctype html><head></head><body>stub</body>");

writeFileSync(join(packageRoot, "dist", "scene-node", "scene", "content.js"), "export default () => ({});");

const env = {
	...process.env,
	CI: "",
	XDG_CONFIG_HOME: join(scratch, "config"),
};
delete env.COZYCLAY_DESKTOP;

function freePort() {
	return new Promise((resolve, reject) => {
		const server = createNetServer();
		server.once("error", reject);
		server.listen(0, "127.0.0.1", () => {
			const { port } = server.address();
			server.close((error) => (error ? reject(error) : resolve(port)));
		});
	});
}

function launch(args, extraEnv = {}) {
	const child = spawn(process.execPath, ["bin/cozyclay.mjs", ...args], {
		cwd: packageRoot,
		env: { ...env, ...extraEnv },
		stdio: ["ignore", "pipe", "pipe"],
		detached: process.platform !== "win32",
	});
	const out = { stdout: "", stderr: "" };
	child.stdout.on("data", (chunk) => { out.stdout += chunk; });
	child.stderr.on("data", (chunk) => { out.stderr += chunk; });
	return { child, out };
}

async function run(args) {
	const { child, out } = launch(args);
	const [code] = await once(child, "exit");
	return { code, ...out };
}

try {
	// --- launch flags -----------------------------------------------------------
	{
		const port = String(await freePort());
		for (const args of [
			["--port", port, ...HOST_FLAGS],
			[`--port=${port}`, "--no-open", "--no-star", "--no-update-check", "--via=installer"],
			// A retired flag stays a no-op.
			["--no-motion", ...HOST_FLAGS],
		]) {
			const result = await run([...args, "--version"]);
			assert.equal(result.stderr.includes("unknown option"), false, `${args.join(" ")} is accepted:\n${result.stderr}`);
			assert.equal(result.code, 0, `${args.join(" ")} exits 0`);
			assert.equal(result.stdout.trim(), version);
		}
		// The check above would catch a removed flag: an unknown one exits 1.
		const unknown = await run(["--no-such-flag", "--version"]);
		assert.equal(unknown.code, 1);
		assert.match(unknown.stderr, /unknown option --no-such-flag/);
		console.log("PASS every flag a host passes is accepted, in both spellings");
	}

	// --- ready lines and the contract route -------------------------------------
	assert.equal(HOST_CONTRACT_VERSION, 2, "contract version pinned; see the header of this file before changing it");
	// A capability may be added; a name that is here stays, because installed hosts look for it.
	assert.deepEqual(HOST_CAPABILITIES, ["project-files", "telemetry-setting", "host-secret", "scene-preview"]);
	const contract = { contract: HOST_CONTRACT_VERSION, version, capabilities: [...HOST_CAPABILITIES] };
	{
		const port = await freePort();
		const url = `http://127.0.0.1:${port}/scene/`;
		const { child, out } = launch(["--port", String(port), ...HOST_FLAGS], { COZYCLAY_DESKTOP: "1" });
		try {
			const deadline = Date.now() + 15_000;
			while (!LEGACY_READY.test(out.stdout)) {
				assert.ok(child.exitCode === null && Date.now() < deadline, `the launcher did not announce itself:\n${out.stdout}\n${out.stderr}`);
				await new Promise((resolve) => setTimeout(resolve, 25));
			}
			const lines = out.stdout.split(/\r?\n/);
			const human = lines.findIndex((line) => LEGACY_READY.test(line));
			const machine = lines.findIndex((line) => line.startsWith("{"));
			assert.ok(machine >= 0 && machine < human, "the JSON ready line comes before the human line");
			assert.deepEqual(JSON.parse(lines[machine]), { cozyclay: "ready", url, ...contract });
			assert.equal(lines[human], `CozyClay is running at ${url}`, "the human line stays word for word");
			assert.equal(lines.filter((line) => LEGACY_READY.test(line)).length, 1, "an installed host's pattern matches one line only");
			assert.equal(LEGACY_READY.exec(lines[human])[1], url);
			console.log("PASS COZYCLAY_DESKTOP=1 prints the JSON ready line before the unchanged human line");

			const contractUrl = `http://127.0.0.1:${port}/__cozyclay/contract`;
			const answer = await fetch(contractUrl);
			assert.equal(answer.status, 200);
			assert.match(answer.headers.get("content-type"), /^application\/json/);
			assert.deepEqual(await answer.json(), contract);
			assert.equal((await fetch(contractUrl, { headers: { origin: `http://127.0.0.1:${port}` } })).status, 200, "the Studio page may read it");
			assert.equal((await fetch(contractUrl, { headers: { origin: "http://example.com" } })).status, 403, "another site may not");
			assert.equal((await fetch(contractUrl, { method: "POST" })).status, 405);
			const html = await (await fetch(url)).text();
			assert.match(html, /name="cozyclay-scene" content="[0-9a-f]{64}" data-scope="bundled"/);
			const legacy = await fetch(new URL("/app/?mode=test", url), { redirect: "manual" });
			assert.equal(legacy.status, 302);
			assert.equal(legacy.headers.get("location"), "/scene/?mode=test");
			for (const path of ["/agent/providers", "/oauth/status", "/workflow/", "/src/App.jsx"]) {
				assert.equal((await fetch(new URL(path, url))).status, 404);
			}
			assert.equal((await fetch(url + "content.js?revision=stale")).status, 409);
			console.log("PASS Desktop opens a live scene and exposes no old agent routes");

			// "telemetry-setting": the host reads the privacy setting the way it reads the contract, and sets it with
			// the Studio's own origin. A source copy never sends, so it is never active here.
			const telemetryUrl = `http://127.0.0.1:${port}/__cozyclay/telemetry`;
			const read = await fetch(telemetryUrl);
			assert.equal(read.status, 200);
			assert.deepEqual(await read.json(), { enabled: true, active: false });
			assert.equal((await fetch(telemetryUrl, { headers: { origin: "http://example.com" } })).status, 403, "another site may not read it");
			const off = await fetch(telemetryUrl, { method: "POST", headers: { origin: `http://127.0.0.1:${port}`, "content-type": "application/json" }, body: JSON.stringify({ enabled: false }) });
			assert.equal(off.status, 200);
			assert.deepEqual(await (await fetch(telemetryUrl)).json(), { enabled: false, active: false });
			assert.equal((await fetch(telemetryUrl, { method: "PUT" })).status, 405);
			console.log("PASS GET /__cozyclay/telemetry answers the privacy setting a host shows");
		} finally {
			await terminateOwned(child);
		}
	}
	{
		// Without the env var nothing changes for a person in a terminal.
		const printed = [];
		announceReady("http://127.0.0.1:5200/app/", version, { env: {}, log: (line) => printed.push(line) });
		assert.deepEqual(printed, ["CozyClay is running at http://127.0.0.1:5200/app/", "Use a Chromium-based browser — Safari and Firefox are not supported."]);
		console.log("PASS without COZYCLAY_DESKTOP the launcher prints only the human lines");
	}
	{
		// "host-secret" (#1490): the host hands a per-launch secret over in a file; the Studio deletes the file and then
		// answers only requests that carry it, as a header (the host's own) or a cookie (its Studio view).
		const secret = "s3cret-for-the-host-contract-test_0123456789";
		const secretFile = join(scratch, "host-secret");
		writeFileSync(secretFile, `${secret}\n`, { mode: 0o600 });
		const port = await freePort();
		const { child, out } = launch(["--port", String(port), ...HOST_FLAGS], { COZYCLAY_DESKTOP: "1", COZYCLAY_HOST_SECRET_FILE: secretFile });
		try {
			const deadline = Date.now() + 15_000;
			while (!LEGACY_READY.test(out.stdout)) {
				assert.ok(child.exitCode === null && Date.now() < deadline, `the launcher did not announce itself:\n${out.stdout}\n${out.stderr}`);
				await new Promise((resolve) => setTimeout(resolve, 25));
			}
			assert.equal(existsSync(secretFile), false, "the Studio deleted the secret file");
			const at = (path, headers = {}) => fetch(`http://127.0.0.1:${port}${path}`, { headers });
			const own = { origin: `http://127.0.0.1:${port}` };
			for (const path of ["/__cozyclay/contract", "/agent/providers", "/app/", "/scene/", "/scene/content.js", "/scene/events", "/scene/query", "/scene/reply", "/oauth/status"]) {
				assert.equal((await at(path)).status, 403, `${path} without the secret`);
				assert.equal((await at(path, own)).status, 403, `${path} with the Studio's own Origin but no secret`);
				assert.equal((await at(path, { "x-cozyclay-host": `${secret}x` })).status, 403, `${path} with a wrong secret`);
			}
			assert.equal((await at("/__cozyclay/contract", { "x-cozyclay-host": secret })).status, 200, "the host's header");
			assert.equal((await at("/app/", { cookie: `other=1; cozyclay_host=${secret}` })).status, 200, "the host's cookie in its Studio view");
			assert.equal((await at("/scene/content.js", { cookie: `cozyclay_host=${secret}`, ...own })).status, 200, "the page's own reads");
			console.log("PASS COZYCLAY_HOST_SECRET_FILE locks the Studio to its host: header or cookie, nothing else");
		} finally {
			await terminateOwned(child);
		}
		// A lock the host asked for and did not get stops the launch instead of running unlocked.
		writeFileSync(secretFile, "short");
		const refused = launch(["--port", String(await freePort()), ...HOST_FLAGS], { COZYCLAY_HOST_SECRET_FILE: secretFile });
		const [code] = await once(refused.child, "exit");
		assert.equal(code, 1);
		assert.match(refused.out.stderr, /COZYCLAY_HOST_SECRET_FILE holds no usable secret/);
		assert.doesNotMatch(refused.out.stdout, LEGACY_READY, "it never listened");
		assert.equal(existsSync(secretFile), false, "the unusable file is deleted too");
		const missing = launch(["--port", String(await freePort()), ...HOST_FLAGS], { COZYCLAY_HOST_SECRET_FILE: join(scratch, "no-such-file") });
		assert.equal((await once(missing.child, "exit"))[0], 1, "a missing file stops the launch");
		console.log("PASS an unusable or missing secret file stops the launch");
	}
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
