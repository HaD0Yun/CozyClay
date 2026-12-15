import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { readScene } from "../bin/scene/file.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const temp = mkdtempSync(join(tmpdir(), "cozyclay scene-"));
const file = join(temp, "content.js");
const main = join(root, "bin/cozyclay.mjs");
const command = (action, options = [], input) => JSON.parse(execFileSync(process.execPath,
	[main, "scene", action, "--file", file, ...options], { cwd: temp, input, encoding: "utf8", stdio: "pipe" }));
const client = new Client({ name: "scene-test", version: "1" });
const call = (name, args = {}) => client.callTool({ name: "scene_" + name, arguments: args });
const parse = result => {
	assert.ok(!result.isError, result.content[0].text);
	return JSON.parse(result.content[0].text);
};
async function rejected(name, args, pattern) {
	const before = readFileSync(file, "utf8");
	const error = await call(name, args);
	assert.equal(error.isError, true);
	assert.match(error.content[0].text, pattern);
	assert.equal(readFileSync(file, "utf8"), before, "rejected write leaves the selected file intact");
}

try {
	const { revision } = command("init");
	assert.throws(() => command("init"), /EEXIST|exists/i);
	const initial = command("read");
	assert.equal(revision, initial.revision);
	assert.match(initial.source, /export default function/);
	const settings = command("config", ["--port", "1"]).mcpServers["cozyclay-scene"];
	assert.equal(settings.command, process.execPath);
	assert.deepEqual(settings.args, [join(root, "bin", "scene", "cli.mjs"), "mcp", "--file", file, "--port", "1"]);
	assert.ok(command("config", ["--serve"]).mcpServers["cozyclay-scene"].args.includes("--serve"));
	await client.connect(new StdioClientTransport({ ...settings, cwd: temp }));
	const list = (await client.listTools()).tools;
	assert.deepEqual(list.map(t => t.name), ["scene_read", "scene_edit", "scene_write", "scene_status", "scene_capture"]);
	assert.deepEqual(parse(await call("read")), initial);
	await rejected("read", { file: "outside.js" }, /Unknown argument/);
	await rejected("write", { revision, source: "export default () => {" }, /SyntaxError/);
	await rejected("edit", { revision, find: "scene", replace: "duplicate" }, /one exact match/);
	await rejected("edit", { revision, find: "not present", replace: "missing" }, /one exact match/);
	await rejected("edit", { revision, find: "Cube", replace: "target", path: "other.js" }, /Unknown argument/);
	await rejected("capture", { frame: -1 }, /Invalid argument/);
	const edited = parse(await call("edit", { revision, find: "Cube", replace: "Animated $& 수박" }));
	assert.equal(edited.changed, true);
	assert.equal(readScene(file).revision, edited.revision);
	const next = command("read");
	assert.match(next.source, /Animated \$& 수박/);
	await rejected("write", { revision, source: initial.source }, /Stale/);
	const restored = command("write", ["--revision", next.revision, "--port", "1"], initial.source);
	assert.equal(restored.revision, revision);
	assert.equal(parse(await call("write", { revision, source: initial.source })).changed, false);
	writeFileSync(file, initial.source + "\n// hand edit\n");
	await rejected("edit", { revision, find: "Cube", replace: "Other" }, /Stale/);
	const before = command("read");
	const final = command("edit", ["--revision", before.revision, "--port", "1"], JSON.stringify({ find: "Cube", replace: "New" }));
	assert.equal(final.revision, parse(await call("read")).revision);
	assert.match(command("read").source, /hand edit/);
	console.log("PASS isolated Three.js scene CLI and MCP share one revision, reject invalid or stale edits");
} finally {
	await client.close();
	rmSync(temp, { force: true, recursive: true });
}
