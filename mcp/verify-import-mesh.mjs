#!/usr/bin/env node
/** import_mesh: path in, admitted asset.import out — the model never sees bytes. */
import assert from "node:assert/strict";
import { closeSync, copyFileSync, ftruncateSync, mkdirSync, openSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ASSET_MAX_SOURCE_BYTES } from "../src/scene-assets.js";
import { mcpToolCategory } from "../src/execution-telemetry.js";
import { normalizeMeshPath } from "./mesh-file.mjs";
import { createToolHandlers, setLiveHub } from "./tool-handlers.mjs";

// Fixtures resolve from this file, so the test runs from any working directory.
const fixtures = fileURLToPath(new URL("../test/fixtures/", import.meta.url));
const glbPath = join(fixtures, "unit-cube.glb");
const objPath = join(fixtures, "unit-cube.obj");
const fbxPath = join(fixtures, "unit-cube.fbx");
const commands = [];

const stove = join(tmpdir(), "stove.glb");
assert.equal(normalizeMeshPath(stove), stove, "an absolute path passes through");
assert.equal(normalizeMeshPath(pathToFileURL(stove).href), stove, "a file URL becomes a plain path");
assert.equal(normalizeMeshPath("~/Downloads/stove.glb", { home: "/home/tester" }), resolve("/home/tester/Downloads/stove.glb"));
// Another user's tilde is not ours to expand; it stays a relative name.
assert.equal(normalizeMeshPath("~other/foo", { home: "/home/tester" }), resolve("~other/foo"));
assert.equal(mcpToolCategory("import_mesh"), "scene_write");
const host = { workspaceId: "workspace", documentEpoch: "document", sceneId: "scene", sceneEpoch: "epoch" };
let revision = 0;
const hub = {
	connected: true,
	command: async (name, args, _workspace, options) => {
		commands.push({ name, args });
		if (name === "inspect_studio") {
			assert.deepEqual(args, { scope: "actions", ids: ["asset.import"] });
			return { context: { host, revision: { scene: revision } }, actions: [{ id: "asset.import", timeoutMs: 30_000 }] };
		}
		assert.equal(name, "run_action", `unexpected live command ${name}`);
		assert.equal(commands.at(-2)?.name, "inspect_studio", "inspect before admission");
		assert.equal(args.name, "run_action");
		assert.equal(args.args.action, "asset.import");
		assert.deepEqual(args.host, host);
		assert.equal(args.expectedRevision, revision);
		assert.equal(options.timeoutMs, 30_000);
		const before = revision++;
		return { ok: true, status: "completed", kind: "job", action: "asset.import", commandId: args.commandId,
			receiptId: `receipt-${revision}`, host, authored: true, revision: { before, after: revision },
			affectedIds: ["mesh"], delta: [{ id: "mesh", after: { name: args.args.args.name } }], checks: {}, warnings: [],
			undo: { historyEntryId: `history-${revision}`, entries: 1, canUndoDirect: true },
			output: { assetId: `mesh-${"a".repeat(32)}`, objectId: "mesh" } };
	},
};
setLiveHub(hub);
const isImport = entry => entry.name === "run_action" && entry.args.args.action === "asset.import";
const imports = () => commands.filter(isImport).map(entry => ({ ...entry, args: entry.args.args.args }));
const tools = createToolHandlers({});
const importMesh = tools.find(tool => tool.name === "import_mesh");
assert.ok(importMesh, "import_mesh tool exists");
assert.equal(importMesh.live, true);
assert.equal(importMesh.annotations.openWorldHint, true);
assert.equal(importMesh.annotations.idempotentHint, false);
assert.match(importMesh.description, /^Unlike place_object, import_mesh /);

const result = await importMesh.handler({ path: glbPath });
const resultText = result.content?.[0]?.text ?? "";
assert.equal(result.isError, undefined, resultText);
assert.match(resultText, /mesh/);
assert.equal(resultText.includes("data:"), false, "no data URL in the tool result");
assert.equal(resultText.includes(Buffer.from("glTF").toString("base64").replace(/=+$/, "")), false, "no file bytes in the tool result");
const meshCmds = imports();
assert.equal(meshCmds.length, 1, "exactly one admitted asset.import");
assert.equal(meshCmds[0].args.placeAs, "mesh");
assert.equal(meshCmds[0].args.mimeType, "model/gltf-binary");
assert.match(meshCmds[0].args.source, /^data:model\/gltf-binary;base64,/);
assert.equal("clay" in meshCmds[0].args, false);
assert.equal("x" in meshCmds[0].args, false);
assert.equal("z" in meshCmds[0].args, false);

commands.length = 0;
const posed = await importMesh.handler({ path: objPath, x: 2, facing: 30, height: 0.5, y: 0.2, clay: true, name: "Kocher" });
assert.equal(posed.isError, undefined, posed.content?.[0]?.text);
const poseCmd = imports()[0];
assert.equal(poseCmd.args.mimeType, "model/obj");
assert.equal(poseCmd.args.x, 2);
assert.equal(poseCmd.args.z, 0, "the omitted axis becomes 0");
assert.equal(poseCmd.args.y, 0.2);
assert.equal(poseCmd.args.rot, 30, "facing becomes rot");
assert.equal(poseCmd.args.height, 0.5);
assert.equal(poseCmd.args.clay, true);
assert.equal(poseCmd.args.name, "Kocher");

commands.length = 0;
const heightOnly = await importMesh.handler({ path: glbPath, height: 0.8 });
assert.equal(heightOnly.isError, undefined, heightOnly.content?.[0]?.text);
const heightCmd = imports()[0];
assert.equal(heightCmd.args.height, 0.8);
assert.equal("x" in heightCmd.args, false);
assert.equal("z" in heightCmd.args, false);

commands.length = 0;
await importMesh.handler({ path: glbPath, clay: false });
assert.equal("clay" in imports()[0].args, false);

commands.length = 0;
const fbx = await importMesh.handler({ path: fbxPath });
assert.equal(fbx.isError, undefined, fbx.content?.[0]?.text);
assert.equal(imports()[0]?.args.mimeType, "model/fbx");

commands.length = 0;
const fromUrl = await importMesh.handler({ path: "file://" + glbPath });
assert.equal(fromUrl.isError, undefined, fromUrl.content?.[0]?.text);

const homeName = `.cozyclay-import-mesh-${process.pid}.glb`;
const homeCopy = join(homedir(), homeName);
copyFileSync(glbPath, homeCopy);
try {
	commands.length = 0;
	const fromHome = await importMesh.handler({ path: "~/" + homeName });
	assert.equal(fromHome.isError, undefined, fromHome.content?.[0]?.text);
	assert.equal(commands.some(isImport), true);
} finally {
	unlinkSync(homeCopy);
}

setLiveHub(null);
const offline = await importMesh.handler({ path: glbPath });
assert.equal(offline.isError, true);
assert.match(offline.content?.[0]?.text ?? "", /import_mesh requires a connected CozyClay editor/i);
setLiveHub(hub);

commands.length = 0;
const missing = await importMesh.handler({ path: join(tmpdir(), "no-such-cozyclay-mesh.glb") });
assert.equal(missing.isError, true);
assert.equal(commands.some(isImport), false);
assert.doesNotMatch(missing.content?.[0]?.text ?? "", /glTF|Kaydara|v 0/, "no file content in the error");

const textPath = join(tmpdir(), `cozy-mesh-${process.pid}.txt`);
writeFileSync(textPath, "hello world\n");
commands.length = 0;
const notMesh = await importMesh.handler({ path: textPath });
assert.equal(notMesh.isError, true);
assert.equal(commands.some(isImport), false);
unlinkSync(textPath);

const oldFbxPath = join(tmpdir(), `cozy-mesh-old-${process.pid}.fbx`);
writeFileSync(oldFbxPath, "; FBX 6.1.0 project file\nFBXVersion: 6100\n");
commands.length = 0;
const oldFbx = await importMesh.handler({ path: oldFbxPath });
assert.equal(oldFbx.isError, true);
assert.equal(commands.some(isImport), false);
unlinkSync(oldFbxPath);

const oversizePath = join(tmpdir(), `cozy-mesh-oversize-${process.pid}.bin`);
const oversizeFd = openSync(oversizePath, "w");
ftruncateSync(oversizeFd, ASSET_MAX_SOURCE_BYTES + 1);
closeSync(oversizeFd);
commands.length = 0;
const oversize = await importMesh.handler({ path: oversizePath });
assert.equal(oversize.isError, true);
assert.equal(commands.some(isImport), false);
unlinkSync(oversizePath);

const dirPath = join(tmpdir(), `cozy-mesh-dir-${process.pid}`);
mkdirSync(dirPath, { recursive: true });
commands.length = 0;
const directory = await importMesh.handler({ path: dirPath });
assert.equal(directory.isError, true);
assert.equal(commands.some(isImport), false);

const linkPath = join(tmpdir(), `cozy-mesh-link-${process.pid}.glb`);
let linked = true;
try {
	symlinkSync(glbPath, linkPath);
} catch (error) {
	if (process.platform !== "win32" || error.code !== "EPERM") throw error;
	linked = false;
	console.log("SKIP symlink rejection: this Windows account cannot create symlinks");
}
if (linked) {
	try {
		commands.length = 0;
		const viaLink = await importMesh.handler({ path: linkPath });
		assert.equal(viaLink.isError, true);
		assert.equal(commands.some(isImport), false);
	} finally {
		try { unlinkSync(linkPath); } catch {}
	}
}
setLiveHub(null);
console.log("PASS verify-import-mesh: path in, admitted asset.import out, pose, rejections");
