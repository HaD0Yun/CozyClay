#!/usr/bin/env node
/** Issue #123: capture_framing_png and import_asset round-trip over a real
 * local LiveHub with a fake editor socket, plus the editor-side dispatcher
 * contract from src/live-control.js. Asserts the command names round-trip
 * unchanged and the result frames carry the documented shapes. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createServer } from "node:net";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

// ws lives in the MCP runtime tree (the root install does not ship it); the
// same resolution tools/run-tests.mjs probes before running the MCP suites.
const mcpRequire = createRequire(fileURLToPath(new URL("../mcp/package.json", import.meta.url)));
const { WebSocket } = mcpRequire("ws");
const { startLiveHub } = await import("../mcp/live-hub.mjs");
const { dispatchLiveFrame, liveControlUrl } = await import("../src/live-control.js");

const reservePort = () => new Promise((resolve, reject) => {
	const server = createServer();
	server.once("error", reject);
	server.listen(0, "127.0.0.1", () => {
		const address = server.address();
		if (!address || typeof address === "string") return reject(new Error("Could not reserve a TCP port."));
		server.close((error) => error ? reject(error) : resolve(address.port));
	});
});
const withTimeout = (promise, label, milliseconds = 10_000) => {
	let timer;
	return Promise.race([
		promise,
		new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(`Timed out waiting for ${label}.`)), milliseconds); }),
	]).finally(() => clearTimeout(timer));
};

// One transparent 1x1 PNG; the canned capture answer only has to survive the
// round trip intact — the browser QA parses real IHDR bytes from the editor.
const CANNED_PNG_DATA_URL = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
// Real fixture models: the hub carries mesh data URLs as opaque strings, so
// any MIME label the importer accepts must arrive unchanged.
const fixtureBytes = (name) => readFileSync(new URL(`./fixtures/${name}`, import.meta.url));
const UNIT_CUBE_BYTES = fixtureBytes("unit-cube.glb");
const UNIT_CUBE_B64 = UNIT_CUBE_BYTES.toString("base64");
const CANNED_GLB_DATA_URL = `data:model/gltf-binary;base64,${UNIT_CUBE_B64}`;
const CANNED_OCTET_GLB_DATA_URL = `data:application/octet-stream;base64,${UNIT_CUBE_B64}`;
const UNIT_OBJ_BYTES = fixtureBytes("unit-cube.obj");
const UNIT_OBJ_B64 = UNIT_OBJ_BYTES.toString("base64");
const CANNED_OBJ_DATA_URL = `data:model/obj;base64,${UNIT_OBJ_B64}`;
const CANNED_PLAIN_OBJ_DATA_URL = `data:text/plain;base64,${UNIT_OBJ_B64}`;
const CANNED_OCTET_OBJ_DATA_URL = `data:application/octet-stream;base64,${UNIT_OBJ_B64}`;
const UNIT_FBX_BYTES = fixtureBytes("unit-cube.fbx");
const UNIT_FBX_B64 = UNIT_FBX_BYTES.toString("base64");
const CANNED_FBX_DATA_URL = `data:model/fbx;base64,${UNIT_FBX_B64}`;
const CANNED_PLAIN_FBX_DATA_URL = `data:text/plain;base64,${UNIT_FBX_B64}`;
const CANNED_OCTET_FBX_DATA_URL = `data:application/octet-stream;base64,${UNIT_FBX_B64}`;

const port = await reservePort();
const hub = await startLiveHub(port);
assert.ok(hub, `LiveHub should bind a reserved loopback port (got ${port})`);

const received = [];
let importFailNext = false;
const socket = new WebSocket(liveControlUrl(port));
const opened = new Promise((resolve, reject) => {
	socket.once("open", resolve);
	socket.once("error", reject);
});
socket.on("message", (raw) => {
	const frame = JSON.parse(raw.toString());
	if (frame.type === "workspace") {
		workspaceReady(frame.handle);
		return;
	}
	if (frame.type !== "cmd") return;
	received.push({ id: frame.id, name: frame.name, args: frame.args });
	const reply = (ok, body) => socket.send(JSON.stringify(
		ok ? { type: "result", id: frame.id, ok: true, value: body } : { type: "result", id: frame.id, ok: false, error: body },
	));
	if (frame.name === "capture_framing_png") {
		reply(true, {
			dataUrl: CANNED_PNG_DATA_URL,
			width: 1920,
			height: 1080,
			frame: 7,
			shotId: "shot-1",
		});
	}
	if (frame.name === "import_asset") {
		if (importFailNext) {
			importFailNext = false;
			reply(false, "The shot renderer is not ready");
			return;
		}
		const mesh = frame.args.placeAs === "mesh";
		reply(true, mesh
			? { assetId: `mesh-${"a".repeat(32)}`, objectId: "mesh" }
			: { assetId: `img-${"a".repeat(32)}`, objectId: "cutout" });
	}
	if (frame.name === "update_object") {
		reply(true, { id: frame.args.id });
	}
});
let workspaceReady;
const workspace = new Promise((resolve) => { workspaceReady = resolve; });
await withTimeout(opened, "fake editor connection");
socket.send(JSON.stringify({ type: "hello", role: "editor", version: 1, workspaceId: "verify-agent-commands" }));
const handle = await withTimeout(workspace, "workspace handshake");

// 1. capture_framing_png: the name travels to the editor untouched and the
// documented value shape comes back to the awaiting caller.
const shot = await withTimeout(hub.command("capture_framing_png", {}, handle));
assert.equal(received.length, 1, "the fake editor should have received exactly one command");
assert.equal(received[0].name, "capture_framing_png");
assert.deepEqual(received[0].args, {});
assert.deepEqual(Object.keys(shot).sort(), ["dataUrl", "frame", "height", "shotId", "width"]);
assert.equal(shot.width, 1920);
assert.equal(shot.height, 1080);
assert.equal(shot.dataUrl, CANNED_PNG_DATA_URL, "the data URL must survive the round trip byte-for-byte");
assert.equal(shot.frame, 7);
assert.equal(shot.shotId, "shot-1");

// 2. import_asset: every argument the caller sends arrives whole at the
// editor, and the result names the asset and the placed object.
const importArgs = {
	name: "QA Card.png",
	mimeType: "image/png",
	dataUrl: CANNED_PNG_DATA_URL,
	placeAs: "cutout",
};
const placed = await withTimeout(hub.command("import_asset", importArgs, handle));
assert.equal(received.length, 2);
assert.equal(received[1].name, "import_asset");
assert.deepEqual(received[1].args, importArgs, "import_asset arguments must round-trip unchanged");
assert.deepEqual(Object.keys(placed).sort(), ["assetId", "objectId"]);
assert.equal(placed.assetId, `img-${"a".repeat(32)}`);
assert.equal(placed.objectId, "cutout");

// 3. backdrop placement is part of the documented arg domain.
const backdrop = await withTimeout(hub.command("import_asset", { ...importArgs, placeAs: "backdrop" }, handle));
assert.deepEqual(received[2].args, { ...importArgs, placeAs: "backdrop" });
assert.deepEqual(Object.keys(backdrop).sort(), ["assetId", "objectId"]);

// 4. An editor rejection surfaces as a failed command, never as silence.
importFailNext = true;
await assert.rejects(
	() => withTimeout(hub.command("import_asset", importArgs, handle)),
	/The shot renderer is not ready/,
);
assert.equal(received.length, 4, "the rejected command still reached the editor");

// 5. Mesh imports: GLB, OBJ and FBX data URLs, under every MIME label the
// importer sniffs past, travel to the editor unchanged, posed or not.
assert.ok(CANNED_GLB_DATA_URL.startsWith("data:model/gltf-binary;base64,"));
const meshArgs = { name: "unit-cube.glb", mimeType: "model/gltf-binary", dataUrl: CANNED_GLB_DATA_URL, placeAs: "mesh", clay: true };
const meshPlaced = await withTimeout(hub.command("import_asset", meshArgs, handle));
assert.equal(received.length, 5);
assert.equal(received[4].name, "import_asset");
assert.deepEqual(received[4].args, meshArgs, "mesh import arguments (clay included) must round-trip unchanged");
assert.deepEqual(Object.keys(meshPlaced).sort(), ["assetId", "objectId"]);
assert.equal(meshPlaced.assetId, `mesh-${"a".repeat(32)}`);
assert.equal(meshPlaced.objectId, "mesh");

const octetGlbArgs = { name: "cooker.glb", mimeType: "application/octet-stream", dataUrl: CANNED_OCTET_GLB_DATA_URL, placeAs: "mesh" };
const octetGlb = await withTimeout(hub.command("import_asset", octetGlbArgs, handle));
assert.deepEqual(received[5].args, octetGlbArgs, "an octet-stream GLB travels unchanged");
assert.deepEqual(Object.keys(octetGlb).sort(), ["assetId", "objectId"]);

const objArgs = { name: "unit-cube.obj", mimeType: "model/obj", dataUrl: CANNED_OBJ_DATA_URL, placeAs: "mesh" };
const objPlaced = await withTimeout(hub.command("import_asset", objArgs, handle));
assert.deepEqual(received[6].args, objArgs, "an OBJ mesh travels unchanged");
assert.equal(objPlaced.assetId, `mesh-${"a".repeat(32)}`);

const plainObjArgs = { ...objArgs, mimeType: "text/plain", dataUrl: CANNED_PLAIN_OBJ_DATA_URL };
await withTimeout(hub.command("import_asset", plainObjArgs, handle));
assert.deepEqual(received[7].args, plainObjArgs, "a text/plain OBJ travels unchanged");

const octetObjArgs = { ...objArgs, mimeType: "application/octet-stream", dataUrl: CANNED_OCTET_OBJ_DATA_URL };
await withTimeout(hub.command("import_asset", octetObjArgs, handle));
assert.deepEqual(received[8].args, octetObjArgs, "an octet-stream OBJ travels unchanged");

const fbxArgs = { name: "unit-cube.fbx", mimeType: "model/fbx", dataUrl: CANNED_FBX_DATA_URL, placeAs: "mesh" };
await withTimeout(hub.command("import_asset", fbxArgs, handle));
assert.deepEqual(received[9].args, fbxArgs, "an FBX mesh travels unchanged");

const octetFbxArgs = { ...fbxArgs, mimeType: "application/octet-stream", dataUrl: CANNED_OCTET_FBX_DATA_URL };
await withTimeout(hub.command("import_asset", octetFbxArgs, handle));
assert.deepEqual(received[10].args, octetFbxArgs, "an octet-stream FBX travels unchanged");

const plainFbxArgs = { ...fbxArgs, mimeType: "text/plain", dataUrl: CANNED_PLAIN_FBX_DATA_URL };
await withTimeout(hub.command("import_asset", plainFbxArgs, handle));
assert.deepEqual(received[11].args, plainFbxArgs, "a text/plain FBX travels unchanged");

const posedArgs = { name: "unit-cube.glb", mimeType: "model/gltf-binary", dataUrl: CANNED_GLB_DATA_URL, placeAs: "mesh", x: 2, z: -1, y: 0.1, rot: 30, height: 0.5 };
await withTimeout(hub.command("import_asset", posedArgs, handle));
assert.deepEqual(received[12].args, posedArgs, "the optional mesh pose travels with the import");

const updateArgs = { id: "mesh", height: 0.5, clay: true };
const updated = await withTimeout(hub.command("update_object", updateArgs, handle));
assert.equal(received[13].name, "update_object");
assert.deepEqual(received[13].args, updateArgs);
assert.deepEqual(updated, { id: "mesh" });

// 6. The editor half of the same contract: dispatchLiveFrame must answer both
// names with the documented result frames, success and failure alike.
const editorHandlers = {
	capture_framing_png: () => ({ dataUrl: CANNED_PNG_DATA_URL, width: 1920, height: 1080, frame: 0, shotId: null }),
	import_asset: async (args) => {
		if (!["cutout", "backdrop", "mesh"].includes(args.placeAs)) {
			throw new Error('placeAs must be "cutout", "backdrop" or "mesh"');
		}
		if (args.placeAs === "mesh") return { assetId: `mesh-${"b".repeat(32)}`, objectId: "mesh" };
		return { assetId: `img-${"b".repeat(32)}`, objectId: "cutout-2" };
	},
	update_object: async (args) => ({ id: args.id }),
};
const okCapture = await dispatchLiveFrame(
	JSON.stringify({ type: "cmd", id: "c1", name: "capture_framing_png", args: {} }),
	editorHandlers,
);
assert.deepEqual(okCapture, {
	type: "result", id: "c1", ok: true,
	value: { dataUrl: CANNED_PNG_DATA_URL, width: 1920, height: 1080, frame: 0, shotId: null },
});
const okImport = await dispatchLiveFrame(
	JSON.stringify({ type: "cmd", id: "c2", name: "import_asset", args: { name: "x.png", dataUrl: CANNED_PNG_DATA_URL, placeAs: "backdrop" } }),
	editorHandlers,
);
assert.deepEqual(okImport, {
	type: "result", id: "c2", ok: true,
	value: { assetId: `img-${"b".repeat(32)}`, objectId: "cutout-2" },
});
const badImport = await dispatchLiveFrame(
	JSON.stringify({ type: "cmd", id: "c3", name: "import_asset", args: { name: "x.png", dataUrl: CANNED_PNG_DATA_URL, placeAs: "wallpaper" } }),
	editorHandlers,
);
assert.deepEqual(badImport, { type: "result", id: "c3", ok: false, error: 'placeAs must be "cutout", "backdrop" or "mesh"' });

const meshValue = { assetId: `mesh-${"b".repeat(32)}`, objectId: "mesh" };
const dispatch = (id, name, args) => dispatchLiveFrame(JSON.stringify({ type: "cmd", id, name, args }), editorHandlers);
assert.deepEqual(
	await dispatch("c4", "import_asset", { name: "unit-cube.glb", mimeType: "model/gltf-binary", dataUrl: CANNED_GLB_DATA_URL, placeAs: "mesh", clay: true }),
	{ type: "result", id: "c4", ok: true, value: meshValue },
);
assert.deepEqual(
	await dispatch("c5", "import_asset", { name: "cooker.glb", mimeType: "application/octet-stream", dataUrl: CANNED_OCTET_GLB_DATA_URL, placeAs: "mesh" }),
	{ type: "result", id: "c5", ok: true, value: meshValue },
);
assert.deepEqual(
	await dispatch("c5b", "import_asset", { name: "unit-cube.obj", mimeType: "model/obj", dataUrl: CANNED_OBJ_DATA_URL, placeAs: "mesh" }),
	{ type: "result", id: "c5b", ok: true, value: meshValue },
);
assert.deepEqual(
	await dispatch("c5c", "import_asset", { name: "unit-cube.fbx", mimeType: "model/fbx", dataUrl: CANNED_FBX_DATA_URL, placeAs: "mesh" }),
	{ type: "result", id: "c5c", ok: true, value: meshValue },
);
assert.deepEqual(
	await dispatch("c6", "update_object", { id: "mesh", height: 0.5, clay: true }),
	{ type: "result", id: "c6", ok: true, value: { id: "mesh" } },
);

// Tear the client down hard before the server: on Linux the WebSocketServer
// never emits "close" while a client is still draining its close handshake,
// so a polite socket.close() here timed out in CI.
const socketClosed = new Promise((resolve) => socket.once("close", resolve));
socket.terminate();
await withTimeout(socketClosed, "fake editor socket close");
for (const client of hub.server.clients) client.terminate();
await withTimeout(new Promise((resolve) => hub.server.close(() => resolve())), "hub close");

const protocol = readFileSync(new URL("../mcp/LIVE-PROTOCOL.md", import.meta.url), "utf8");
assert.match(protocol, /data:model\/fbx/, "LIVE-PROTOCOL.md documents FBX mesh data URLs");
assert.match(protocol, /glTF magic first, then FBX/, "LIVE-PROTOCOL.md documents the sniff order: glTF, then FBX, then OBJ");
assert.match(protocol, /x\?, y\?, z\?, rot\?, height\?/, "LIVE-PROTOCOL.md documents the optional mesh pose on import_asset");
assert.match(protocol, /missing axis is 0/, "LIVE-PROTOCOL.md documents the partial floor pose");
console.log("PASS verify-live-agent-commands: capture_framing_png and import_asset (cutout/backdrop/mesh) round-trip, result shapes, rejection path, editor dispatch");
