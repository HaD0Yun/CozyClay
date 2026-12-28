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

import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

import { terminateOwned } from "../../tools/process-supervisor.mjs";
import { computePackageDigest } from "../../bin/package-signature.mjs";

const REPO = new URL("../..", import.meta.url);
const stateRoot = mkdtempSync(join(tmpdir(), "cozyclay-package-telemetry-"));
const packageRoot = join(stateRoot, "package");
cpSync(new URL("../../bin", import.meta.url), join(packageRoot, "bin"), { recursive: true });
cpSync(new URL("../../dist/scene-node", import.meta.url), join(packageRoot, "dist", "scene-node"), { recursive: true });
cpSync(new URL("../../package.json", import.meta.url), join(packageRoot, "package.json"));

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

async function withServer(env, args, run) {
	const { child, output } = launch(await freePort(), args, env);
	try {
		const ready = await output.waitFor(/CozyClay is running at (http:\/\/[^\s]+)/);
		await run(new URL(ready[1]).origin, output);
	} finally {
		await terminateOwned(child);
	}
}

try {
	const status = await sourceCommand("telemetry", "status");
	assert.equal(status.code, 0);
	assert.match(status.output, /Telemetry: off \(source checkout\)/);
	const osLabel = { darwin: "macos", win32: "windows", linux: "linux" }[process.platform] ?? "unknown";
	for (const [source, expected] of [["unlisted-source", null], ["installer", "installer"]]) {
		const config = join(stateRoot, source);
		let installationId;
		for (const first of [true, false]) {
			await withServer({ XDG_CONFIG_HOME: config }, ["--via", source], async (origin, output) => {
				assert.equal(output.all().includes("ignoring --via " + source), expected === null);
				const response = await fetch(origin + "/app/?lang=en");
				assert.equal(response.url, origin + "/scene/?lang=en");
				const html = await response.text();
				const persisted = JSON.parse(readFileSync(join(config, "cozyclay", "state.json"), "utf8"));
				assert.equal(persisted.telemetryFirstLaunchHeardFrom ?? null, expected);
				if (first) installationId = persisted.installationId;
				assert.ok(installationId);
				assert.equal(persisted.installationId, installationId);
				assert.doesNotMatch(html, /__COZYCLAY_RUNTIME__|__COZYCLAY_LIVE__/);
				assert.ok(!html.includes(installationId), "no installation identifier in the editor");
				await fetch(origin + "/scene/");
				const sent = await sentToSink(1);
				assert.equal(sent.length, 1, "one launch per process regardless of reloads");
				const { api_key, ...payload } = sent[0];
				assert.equal(typeof api_key, "string");
				assert.deepEqual(payload, {
					url: "/e/", event: "cli:launched", distinct_id: installationId,
					properties: {
						distribution: "npm", app_version: packageMetadata.version, origin_kind: "local", os: osLabel, install_kind: "npx",
						launch_host: expected ?? "none", launch_entry: "studio", internal_qa: false, first_launch: first, update_status: "unknown",
						$process_person_profile: false,
					},
				});
			});
		}
	}

	await withServer({}, [], async (origin) => {
		const route = origin + "/__cozyclay/telemetry";
		const read = async () => (await fetch(route)).json();
		const post = (from, enabled) => fetch(route, {
			method: "POST", headers: from ? { origin: from } : {}, body: JSON.stringify({ enabled }),
		});
		assert.deepEqual(await read(), { enabled: true, active: true });
		for (const from of [null, "http://example.com"]) assert.equal((await post(from, false)).status, 403);
		assert.equal((await post(origin, "false")).status, 400);
		assert.equal((await post(origin, false)).status, 200);
		assert.deepEqual(await read(), { enabled: false, active: false });
		await fetch(origin + "/scene/");
		assert.deepEqual(await sentToSink(0), []);
	});
	assert.match((await command("telemetry", "status")).output, /Telemetry: off/);
	assert.match((await command("telemetry", "on")).output, /Telemetry: on/);
	for (const env of [{ COZYCLAY_TELEMETRY: "0" }, { DO_NOT_TRACK: "1" }, { GITHUB_ACTIONS: "true" }]) {
		await withServer(env, [], async (origin) => {
			await fetch(origin + "/scene/");
			assert.deepEqual(await sentToSink(0), []);
		});
	}

	// The editor is the same one whoever serves it: `cozyclay` in a folder, cclay scene serve, or an agent's MCP server.
	const launcher = join(packageRoot, "bin", "cozyclay.mjs"), quiet = { COZYCLAY_NO_UPDATE_CHECK: "1", COZYCLAY_DESKTOP: "" };
	const telemetryOn = { ...process.env, CI: "", GITHUB_ACTIONS: "", COZYCLAY_TELEMETRY: "", DO_NOT_TRACK: "", XDG_CONFIG_HOME: stateRoot, ...quiet };
	const project = join(stateRoot, "project"), empty = join(stateRoot, "empty"), own = join(project, "scene", "content.js");
	const example = readFileSync(join(packageRoot, "dist/scene-node/scene/content.js"), "utf8");
	mkdirSync(join(project, "scene"), { recursive: true });
	mkdirSync(empty);
	const folderScene = example.replace("export default", "// the folder's own scene\nexport default");
	assert.notEqual(folderScene, example);
	writeFileSync(own, folderScene);
	async function served(args, { cwd, env = {}, line = /CozyClay is running at (http:\/\/[^\s]+)/ }, check) {
		const child = spawn(process.execPath, [launcher, ...args], { cwd, env: { ...telemetryOn, ...env }, stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32" });
		const output = outputWatcher(child);
		try { await check(new URL((await output.waitFor(line))[1]).origin, output.all()); }
		finally { await terminateOwned(child); }
	}
	const entries = async expected => (await sentToSink(expected.length)).map(event => event.properties.launch_entry);
	const sceneOf = async origin => (await fetch(origin + "/scene/content.js")).text();
	const plain = async () => ["--port", String(await freePort()), "--no-open", "--no-star", "--no-update-check"];

	await served(await plain(), { cwd: project }, async (origin, said) => {
		assert.match(said, /Opening the scene of this folder/);
		assert.equal(await sceneOf(origin), folderScene, "cozyclay opens the scene of the folder it runs in");
		assert.deepEqual(await entries([]), [], "nothing is counted before a page is open");
		await fetch(origin + "/scene/");
		assert.deepEqual(await entries(["studio"]), ["studio"]);
	});
	await served(await plain(), { cwd: empty }, async (origin, said) => {
		assert.doesNotMatch(said, /this folder/);
		assert.equal(await sceneOf(origin), example, "a folder without a scene gets the example");
	});
	await served(await plain(), { cwd: project, env: { COZYCLAY_DESKTOP: "1" } }, async origin => {
		assert.equal(await sceneOf(origin), example, "a host app names its scene or gets the example");
	});
	await served([...await plain(), "--file", own], { cwd: empty }, async origin => assert.equal(await sceneOf(origin), folderScene));
	// The page reports through the server it came from, and only the listed events.
	await served(await plain(), { cwd: project }, async origin => {
		const config = await (await fetch(origin + "/__cozyclay/analytics")).json();
		assert.equal(config.relay, true);
		const post = event => fetch(origin + "/__cozyclay/e/", { method: "POST", headers: { origin }, body: JSON.stringify({ event, properties: { boot: "lt2s" } }) });
		assert.equal((await post("studio:ready")).status, 204);
		assert.equal((await post("private:thing")).status, 400);
		assert.deepEqual((await sentToSink(1)).map(({ event, properties }) => [event, properties.boot, properties.app_version]), [["studio:ready", "lt2s", packageMetadata.version]]);
	});
	const serve = ["scene", "serve", "--port", "0"], address = /(http:\/\/127[^\s]+)/;
	await served(serve, { cwd: project, line: address }, async origin => {
		await fetch(origin + "/scene/");
		await fetch(origin + "/scene/");
		assert.deepEqual(await entries(["serve"]), ["serve"]);
	});
	await served(serve, { cwd: project, line: address, env: { DO_NOT_TRACK: "1" } }, async origin => {
		await fetch(origin + "/scene/");
		assert.deepEqual(await entries([]), []);
	});
	for (const [env, expected] of [[{}, ["mcp"]], [{ COZYCLAY_TELEMETRY: "0" }, []]]) {
		const agent = new Client({ name: "telemetry", version: "1" });
		await agent.connect(new StdioClientTransport({ command: process.execPath, args: [launcher, "mcp", "--port", "0"], cwd: project, env: { ...telemetryOn, ...env }, stderr: "ignore" }));
		try {
			const status = JSON.parse((await agent.callTool({ name: "scene_status", arguments: {} })).content[0].text);
			const calls = await sentToSink(expected.length);
			assert.deepEqual(calls.map(({ event, properties }) => [event, properties.surface, properties.client, properties.calls, properties.tool_status]),
				expected.map(() => ["agent:tools_used", "mcp", "other", 1, 1]), "an agent that only works on the file opens no editor, and its tools are counted");
			await fetch(status.url);
			assert.deepEqual(await entries(expected), expected);
		} finally { await agent.close(); }
	}
	console.log("PASS signed launch, its three entries, the folder's own scene, opt-out, source checkout and privacy boundary");
} finally {
	sink.closeAllConnections();
	sink.close();
	rmSync(stateRoot, { recursive: true, force: true });
}
