// Run the staged code with no reference to the checkout's dependency tree.
// Cross-built Windows folders can exercise the same portable part on Linux.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { createServer, get } from "node:http";
import { once } from "node:events";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { brotliDecompressSync } from "node:zlib";

function size(folder) {
	return readdirSync(folder, { withFileTypes: true }).reduce((sum, item) => {
		const file = join(folder, item.name);
		return sum + (item.isDirectory() ? size(file) : item.isFile() ? statSync(file).size : 0);
	}, 0);
}

const request = (url, encoding) => new Promise((resolve, reject) => {
	get(url, { headers: { "accept-encoding": encoding } }, async response => {
		try {
			const chunks = [];
			for await (const chunk of response) chunks.push(chunk);
			resolve({ bytes: Buffer.concat(chunks), headers: response.headers });
		} catch (error) { reject(error); }
	}).on("error", reject);
});

async function checkAssets(studio, load) {
	const { findStudioFile, serveFile } = await load("bin/studio-files.mjs");
	const aliases = JSON.parse(readFileSync(join(studio, "dist-runtime/wasm.json")));
	assert.deepEqual(Object.keys(aliases), ["viewport/cc_viewport_bg.wasm"]);
	const server = createServer((req, res) => serveFile(req, res, findStudioFile(req.url)));
	server.listen(0, "127.0.0.1");
	await once(server, "listening");
	try {
		assert.equal(findStudioFile("/../package.json"), null);
		const project = "/tutorial/cafe.cclayproject";
		const tutorial = await request(`http://127.0.0.1:${server.address().port}${project}`, "br");
		assert.equal(tutorial.headers["content-encoding"], "br");
		assert.ok(brotliDecompressSync(tutorial.bytes).equals(readFileSync(new URL("../public" + project, import.meta.url))));
		for (const [path, name] of Object.entries(aliases)) {
			assert.ok(!existsSync(join(studio, "dist/assets", name)));
			const url = `http://127.0.0.1:${server.address().port}/assets/${name}`;
			const compressed = await request(url, "gzip, br");
			assert.equal(compressed.headers["content-type"], "application/wasm");
			assert.equal(compressed.headers["content-encoding"], "br");
			const plain = await request(url, "identity, br;q=0");
			assert.equal(plain.headers["content-encoding"], undefined);
			assert.ok(plain.bytes.equals(brotliDecompressSync(compressed.bytes)));
			assert.ok(plain.bytes.equals(readFileSync(new URL("../src/kernel/" + path, import.meta.url))));
		}
	} finally {
		server.close();
	}
	const kernel = await (await load("src/kernel/kernel-wasm.js")).loadKernelWasm();
	assert.equal(kernel.call({ method: "version" }).ok, true);
	const view = await (await load("src/kernel/view-wasm.js")).loadViewWasm();
	assert.equal(typeof view.view, "function");
}

export async function checkRuntime(app, studio, node) {
	const load = name => import(pathToFileURL(join(studio, name)).href);
	const model = join(studio, "dist/models/cozy-poser-v1.onnx");
	const bytes = size(studio), modelBytes = existsSync(model) ? statSync(model).size : 0;
	const mib = n => (n / 1048576).toFixed(2);
	console.log(`Installed file sizes: app ${mib(size(app))} MiB, studio ${mib(bytes)} MiB, optional model ${mib(modelBytes)} MiB`);
	assert.ok(bytes - modelBytes < 32 * 1048576, "Studio resources excluding optional model must fit in 32 MiB");
	assert.equal(readdirSync(join(studio, "dist/assets")).some(name => /^ort-wasm-.*\.wasm\.br$/.test(name)), !!modelBytes);
	await checkAssets(studio, load);
	const { ensureMcpRuntime } = await load("bin/mcp-runtime.mjs");
	assert.equal(await ensureMcpRuntime(), studio, "the packaged CLI can use the bundled agent tools offline");
	const { PROVIDERS, loadProvider } = await load("bin/agent/providers.mjs");
	for (const { id } of PROVIDERS) assert.equal((await loadProvider(id, { env: {} })).id, id);
	const { claudeSdkUrl } = await load("bin/agent/claude-code-executable.mjs");
	const sdk = await import(claudeSdkUrl());
	assert.equal(typeof sdk.query, "function");
	const { z } = await load("node_modules/zod/index.mjs");
	const tool = sdk.tool("read", "Read a named object", { name: z.string() }, async () => ({ content: [] }));
	const server = sdk.createSdkMcpServer({ name: "cozyclay-tools", version: "1.0.0", tools: [tool] });
	assert.equal(server.type, "sdk");
	await server.instance.close();
	// Check the same lazy provider SDKs, OAuth loaders and worker entry that pi resolves at runtime.
	const pi = "node_modules/@earendil-works/";
	for (const path of ["api", "auth/oauth"]) {
		const dir = pi + "pi-ai/dist/" + path;
		for (const file of readdirSync(join(studio, dir))) if (file.endsWith(".js")) await load(dir + "/" + file);
	}
	await load("bin/agent/pi-tools.mjs");
	await load("mcp/live-hub.mjs");
	const { CodemodeSandbox } = await load(pi + "pi-codemode/dist/index.js");
	const sandbox = new CodemodeSandbox({ tools: [], timeoutMs: 10000, memoryLimitBytes: 32 * 1024 * 1024 });
	try {
		const answer = await sandbox.execute("return 6 * 7;");
		assert.equal(answer.value, 42, JSON.stringify(answer));
	} finally {
		await sandbox.close();
	}
	const input = { jsonrpc: "2.0", id: 1, method: "initialize", params: {
		protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "package-test", version: "1" },
	} };
	const mcp = spawnSync(node, [join(studio, "mcp/server.mjs")], {
		input: JSON.stringify(input) + "\n", encoding: "utf8", timeout: 20_000, windowsHide: true,
	});
	assert.equal(mcp.status, 0, mcp.error?.message || mcp.stderr);
	assert.equal(JSON.parse(mcp.stdout).result.serverInfo.name, "cozyclay-mcp");
}
