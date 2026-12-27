#!/usr/bin/env node
// Install the actual tarball outside the source tree, without registry access
// or the editor's development dependencies, then use its public entry points.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

const temp = realpathSync(mkdtempSync(join(tmpdir(), "cozyclay-isolation-"))); // macOS keeps its temp folder behind a link
const root = join(temp, "node_modules", "cozyclay");
const cli = join(root, "bin", "cozyclay.mjs");
const entry = join(root, "bin", "scene", "cli.mjs");
const file = join(temp, "my scene.js");
const npm = (cwd, ...args) => {
	const via = process.env.npm_execpath;
	return execFileSync(via ? process.execPath : "npm", [...(via ? [via] : []), ...args,
		"--offline", "--ignore-scripts", "--no-audit", "--no-fund", "--cache", join(temp, "cache")],
	{ cwd, encoding: "utf8", stdio: "pipe" });
};
const run = (...args) => JSON.parse(execFileSync(process.execPath, args, { cwd: temp, encoding: "utf8" }));
const client = new Client({ name: "package-isolation", version: "1" });
try {
	const [pack] = JSON.parse(npm(new URL("../..", import.meta.url), "pack", "--json", "--pack-destination", temp));
	writeFileSync(join(temp, "package.json"), '{"private":true}');
	npm(temp, "install", join(temp, pack.filename));
	const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
	assert.deepEqual(Object.keys(pkg.dependencies ?? {}), []);
	assert.ok(!existsSync(join(root, "node_modules")));
	assert.ok(!existsSync(join(root, "src")));
	assert.ok(existsSync(join(root, "dist", "scene-node", "scene", "index.html")));
	assert.ok(existsSync(join(root, "dist", "scene-node", "scene", "content.js")));
	const { revision } = run(cli, "scene", "init", "--file", file);
	const saved = run(entry, "read", "--file", file);
	assert.equal(saved.revision, revision);
	const config = run(cli, "scene", "config", "--file", file).mcpServers["cozyclay-scene"];
	assert.equal(config.args[0], entry);
	await client.connect(new StdioClientTransport({ command: process.execPath, args: [cli, "mcp", "--file", file], cwd: temp }));
	assert.deepEqual((await client.listTools()).tools.map(t => t.name),
		["scene_read", "scene_edit", "scene_write", "scene_status", "scene_control", "scene_export", "scene_capture"]);
	const result = await client.callTool({ name: "scene_read", arguments: {} });
	assert.deepEqual(JSON.parse(result.content[0].text), { ...saved, revision: revision.slice(0, 8) });
	console.log("PASS offline npm install and scene file round trip over CLI and MCP");
} finally {
	await client.close();
	rmSync(temp, { recursive: true, force: true });
}
