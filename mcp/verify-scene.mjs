import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { commitScene, readScene } from "../bin/scene/file.mjs";
import { readExcerpt } from "../bin/scene/changes.mjs";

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
	return error.content[0].text;
}

async function checkHostedPreview() {
	const hostFile = join(temp, "secret");
	const secret = randomUUID();
	writeFileSync(hostFile, secret, { mode: 0o600 });
	const hosted = new Client({ name: "desktop-test", version: "1" });
	try {
		await hosted.connect(new StdioClientTransport({
			command: process.execPath, args: [main, "mcp", "--serve", "--port", "0", "--file", file],
			env: { COZYCLAY_HOST_SECRET_FILE: hostFile }, cwd: temp, stderr: "pipe",
		}));
		const status = parse(await hosted.callTool({ name: "scene_status", arguments: {} }));
		assert.equal(status.serving, true);
		assert.equal(status.connected, false);
		assert.equal(JSON.stringify(status).includes(secret), false);
		assert.equal((await fetch(status.url)).status, 403);
		assert.equal((await fetch(status.url, { headers: { "x-cozyclay-host": secret } })).status, 200);
		assert.throws(() => readFileSync(hostFile), /ENOENT/);
	} finally { await hosted.close(); }
}

// A plugin starts "cozyclay mcp" in every folder its client opens.
async function checkFirstRun() {
	const open = async (folder, port) => {
		const agent = new Client({ name: "first-run", version: "1" });
		mkdirSync(folder, { recursive: true });
		await agent.connect(new StdioClientTransport({ command: process.execPath, args: [main, "mcp", "--port", String(port)], cwd: folder, stderr: "pipe" }));
		return { agent, use: async (name, args = {}) => parse(await agent.callTool({ name: "scene_" + name, arguments: args })) };
	};
	const folder = join(temp, "new project"), saved = join(folder, "scene", "content.js");
	const one = await open(folder, 0);
	const others = [];
	try {
		const { revision, source } = await one.use("read");
		const idle = await one.use("status");
		assert.equal(idle.unsaved, true);
		assert.equal(idle.serving, false);
		assert.equal(existsSync(join(folder, "scene")), false, "looking around leaves no trace in the folder");
		const tooMany = Array.from({ length: 9 }, (_, i) => i * 10);
		const made = await one.use("write", { revision, source: source.replace('"Scene"', '"First"'), frames: tooMany });
		assert.equal(made.unchanged, undefined, "nine review frames do not cost the scene that came with them");
		assert.deepEqual(made.leftOut, { frames: [80] });
		assert.match(readFileSync(saved, "utf8"), /"First"/);
		const { url, serving } = await one.use("status");
		assert.equal(serving, true, "the editor is served once there is a scene");
		assert.equal((await fetch(url)).status, 200);
		const port = Number(new URL(url).port);
		const same = await open(folder, port), other = await open(join(temp, "other project"), port);
		others.push(same.agent, other.agent);
		assert.equal((await same.use("status")).url, url, "a second client of the same scene shares its editor");
		await other.use("write", { revision, source });
		const apart = await other.use("status");
		assert.equal(apart.serving, true);
		assert.notEqual(apart.url, url, "another project gets an editor of its own");
	} finally { for (const agent of [...others, one.agent]) await agent.close(); }
}

try {
	await checkFirstRun();
	const { revision } = command("init");
	await checkHostedPreview();
	assert.throws(() => command("init"), /EEXIST|exists/i);
	const initial = command("read");
	assert.equal(revision, initial.revision);
	// Over MCP a revision is its first eight characters, and only an unchanged save says so.
	const told = value => value.slice(0, 8), brief = { ...initial, revision: told(revision) };
	assert.match(initial.source, /export default function/);
	const settings = command("config", ["--port", "1"]).mcpServers["cozyclay-scene"];
	assert.equal(settings.command, process.execPath);
	assert.deepEqual(settings.args, [join(root, "bin", "scene", "cli.mjs"), "mcp", "--file", file, "--port", "1"]);
	assert.ok(command("config", ["--serve"]).mcpServers["cozyclay-scene"].args.includes("--serve"));
	await client.connect(new StdioClientTransport({ ...settings, cwd: temp }));
	const list = (await client.listTools()).tools;
	assert.deepEqual(list.map(t => t.name), ["scene_read", "scene_edit", "scene_write", "scene_status", "scene_control", "scene_export", "scene_capture"]);
	assert.deepEqual(parse(await call("read")), brief);
	const excerpt = parse(await call("read", { find: "Cube", context: 0 }));
	assert.deepEqual(excerpt, { ...command("read", ["--find", "Cube", "--context", "0"]), revision: told(revision) });
	assert.equal(excerpt.truncated, false);
	assert.deepEqual(excerpt.matches, [{ line: initial.source.split("\n").findIndex(s => s.includes("Cube")) + 1,
		source: '\tshape.name = "Cube";\n' }]);
	assert.deepEqual(parse(await call("read", { find: "unmatched" })).matches, []);
	const crlf = { source: "first\r\nsecond\r\nthird\r\nfourth\r\n", revision };
	assert.deepEqual(readExcerpt(crlf, "second\r\nthird\r\n", 0).matches, [{ line: 2, source: "second\r\nthird\r\n" }]);
	const huge = readExcerpt({ source: "0".repeat(100000) + "target", revision }, "target");
	assert.equal(huge.truncated, true);
	assert.ok(huge.matches[0].source.endsWith("target") && huge.matches[0].source.length <= 16384);
	assert.deepEqual(parse(await call("read", { context: 1 })), brief, "context without find reads the whole module");
	await rejected("read", { find: "Cube", context: 41 }, /Invalid argument/);
	await rejected("read", { file: "outside.js" }, /Unknown argument/);
	await rejected("write", { revision, source: "export default () => {" }, /SyntaxError/);
	await rejected("edit", { revision, find: "scene", replace: "duplicate" }, /one exact match/);
	await rejected("edit", { revision, find: "not present", replace: "missing" }, /one exact match/);
	await rejected("edit", { revision, find: "Cube", replace: "target", path: "other.js" }, /Unknown argument/);
	await rejected("capture", { frame: -1 }, /Invalid argument/);
	assert.throws(() => command("status", ["--frames", "0"]), /Supply --inspect/);
	await rejected("status", { frames: [0], inspect: [""] }, /Invalid argument/);
	await rejected("capture", { frame: 0, frames: [0] }, /either frame/);
	await rejected("capture", { frames: Array(9).fill(0) }, /Invalid argument/);
	await rejected("capture", { frames: [1.5] }, /Invalid argument/);
	const edits = [{ find: "title", replace: "Cube" }, { find: "Cube", replace: "Moon $&" }];
	await rejected("edit", { revision, edits, find: "Cube" }, /either/);
	await rejected("edit", { revision, edits, inspect: ["Cube"] }, /Supply frames/);
	await rejected("edit", { revision, edits: [edits[0], { find: "title", replace: "extra", path: "other" }] }, /Unknown argument/);
	await rejected("edit", { revision, edits: [] }, /Invalid argument/);
	await rejected("edit", { revision, edits: [["Cube"]] }, /Invalid argument/);
	await rejected("edit", { revision, edits: [["Cube", "Box", "extra"]] }, /Invalid argument/);
	await rejected("edit", { revision, edits: [["Cube", 4]] }, /Invalid argument/);
	await rejected("edit", { revision, edits: [["", "Box"]] }, /non-empty/);
	await rejected("edit", { revision, edits: [["Cube", "Box"], ["shape.castShadow = 1", ""]] }, /Nearby source: .*shape\.name = /);
	await rejected("edit", { revision, edits: [["new T.Scene()", "{"]] }, /SyntaxError/);
	const short = parse(await call("edit", { revision, edits: [["Cube", "Box"], ["title", "Fly"]] }));
	assert.equal(command("read").source, initial.source.replace("Cube", "Box").replace("title", "Fly"));
	await rejected("edit", { revision, edits: [["Box", "Old"]] }, /Stale/);
	const undo = command("edit", ["--revision", short.revision, "--port", "1"],
		JSON.stringify({ edits: [["Box\"", "Cube\""], { find: "Fly", replace: "title" }] }));
	assert.equal(undo.revision, revision);
	await rejected("edit", { edits: [["Cube", "Moon"]] }, /Stale .*scene_read/);
	await call("read");
	const bare = parse(await call("edit", { edits: [["Cube", "Moon"], ["title", "title"]] }));
	assert.deepEqual(bare.noEffect, [2]);
	assert.equal(parse(await call("edit", { edits: [["Moon", "Cube"]] })).revision, told(revision));
	const error = await rejected("edit", { revision, edits: [["Cube", "Berry"], ["position.y = 5", ""], ["scene", ""]] }, /ONLY 2, 3/);
	const retry = error.match(/retry:"([a-f0-9]{12})"/)[1];
	const repairs = [["position.y = 0.5", "position.y = 1"], ["title", "Zoom"]];
	await rejected("edit", { revision, retry, edits: repairs.slice(0, 1) }, /exactly 2/);
	await rejected("edit", { revision, retry: "invalid", edits: repairs }, /Invalid argument/);
	const fixed = parse(await call("edit", { revision, retry, edits: repairs }));
	assert.equal(command("read").source, initial.source.replace("Cube", "Berry").replace("position.y = 0.5", "position.y = 1").replace("title", "Zoom"));
	assert.equal(parse(await call("write", { revision: fixed.revision, source: initial.source })).revision, told(revision));
	await rejected("edit", { revision, retry, edits: repairs }, /Expired/);
	await rejected("edit", { revision, edits: [...edits, { find: "missing", replace: "" }] }, /Edit 3/);
	await rejected("edit", { revision, edits: [...edits, { find: '"Cube"', replace: "" }] }, /overlaps/);
	await rejected("edit", { revision, edits: [...edits, { find: "new T.Scene()", replace: "{" }] }, /SyntaxError/);
	const batch = parse(await call("edit", { revision, edits, frames: [0] }));
	assert.equal(batch.unchanged, undefined);
	assert.ok(batch.captureError || batch.error, "disconnected review must be explicit");
	assert.equal(command("read").source, initial.source.replace("Cube", () => "Moon $&").replace("title", "Cube"));
	await rejected("edit", { revision, edits }, /Stale/);
	assert.equal(parse(await call("write", { revision: batch.revision, source: initial.source })).revision, told(revision));
	const edited = parse(await call("edit", { revision, find: "Cube", replace: "Animated $& 수박" }));
	assert.equal(edited.unchanged, undefined);
	assert.equal(told(readScene(file).revision), edited.revision);
	const next = command("read");
	assert.match(next.source, /Animated \$& 수박/);
	await rejected("write", { revision, source: initial.source }, /Stale/);
	const restored = command("write", ["--revision", next.revision, "--port", "1"], initial.source);
	assert.equal(restored.revision, revision);
	assert.equal(parse(await call("write", { revision, source: initial.source })).unchanged, true);
	writeFileSync(file, initial.source + "\n// hand edit\n");
	await rejected("edit", { revision, find: "Cube", replace: "Other" }, /Stale/);
	const before = command("read");
	const final = command("edit", ["--revision", before.revision, "--port", "1"], JSON.stringify({ find: "Cube", replace: "New" }));
	assert.equal(told(final.revision), parse(await call("read")).revision);
	assert.match(command("read").source, /hand edit/);
	const manual = readScene(file).source + "// concurrent save\n";
	await assert.rejects(commitScene(file, { revision: final.revision, edits: [{ find: "New", replace: "Other" }] },
		async () => writeFileSync(file, manual)), /Stale/);
	assert.equal(readScene(file).source, manual);
	console.log("PASS isolated Three.js scene CLI and MCP share excerpts and atomic batches, reject invalid or stale edits");
} finally {
	await client.close();
	rmSync(temp, { force: true, recursive: true });
}
