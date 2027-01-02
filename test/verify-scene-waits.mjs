// What an agent waits for between a call and its picture: reads side by side, changes in order, one editor, and the
// helpers a module is built with, which were made faster and must answer to the last bit what they did.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { initScene, readScene } from "../bin/scene/file.mjs";
import { inOrder } from "../bin/scene/mcp.mjs";
import { clientPreview, showsScene } from "../bin/scene/preview.mjs";
import { sceneChannel } from "../bin/scene/channel.mjs";
import { EventEmitter } from "node:events";
import { createServer } from "node:http";
import { Readable } from "node:stream";
import { Color } from "three";
import { surroundings } from "../src/scene-node/surroundings.js";
import { warmUp } from "../src/scene-node/warm-up.js";
import { noise } from "../src/scene-node/noise.js";
import { looseThree as T } from "../src/scene-node/loose-three.js";

// Reads that come together overlap. A change waits for them, and what follows waits for the change.
{
	const calls = inOrder(), log = [];
	const work = (name, ms) => async () => { log.push("+" + name); await new Promise(resolve => setTimeout(resolve, ms)); log.push("-" + name); };
	await calls.start("scene_capture", work("a", 20));
	await calls.start("scene_capture", work("b", 5));
	await calls.start("scene_edit", work("edit", 10));
	await calls.start("scene_capture", work("c", 1));
	await calls.start("scene_write", work("write", 1));
	await calls.idle();
	assert.deepEqual(log, ["+a", "+b", "-b", "-a", "+edit", "-edit", "+c", "-c", "+write", "-write"]);
}

// The server waits longer for the answer about a scene that the editor gives longer to build, and never without end.
{
	const folder = mkdtempSync(join(tmpdir(), "cozy-waits-")), file = join(folder, "content.js"), timers = [], clock = globalThis.setTimeout;
	initScene(file);
	const { scope, revision } = readScene(file), channel = sceneChannel(file), response = () => Object.assign(new EventEmitter(), { text: "", writeHead() {}, write(part) { this.text += part; }, end(part) { this.text += part ?? ""; } });
	const call = (path, headers, data) => { const res = response(); return channel(Object.assign(Readable.from(data ? [Buffer.from(JSON.stringify(data))] : []), { method: data ? "POST" : "GET", headers: { host: "h", "content-type": "application/json", ...headers } }), res, path).then(() => res); };
	const page = { origin: "http://h" }, editor = await call("/scene/events", page);
	globalThis.setTimeout = (run, ms, ...rest) => { timers.push(ms); return clock(run, ms, ...rest); };
	try {
		const waits = [];
		for (const allowance of [7500, 20000, 1e9, "x"]) {
			await call("/scene/query", {}, { scope, revision, action: "status" });
			waits.push(timers.filter(ms => ms >= 10000).at(-1));
			const id = [...editor.text.matchAll(/"id":"([^"]+)"/g)].at(-1)[1];
			await call("/scene/reply", page, { id, result: {}, allowance });
		}
		assert.deepEqual(waits, [15000, 15000, 27500, 47500]);
	} finally {
		globalThis.setTimeout = clock;
		channel.close();
		rmSync(folder, { recursive: true, force: true });
	}
}

// Calls that come together open one editor, and whose scene a port shows is told without asking the page.
{
	const folder = mkdtempSync(join(tmpdir(), "cozy-waits-")), file = join(folder, "content.js"), other = join(folder, "other.js");
	initScene(file);
	initScene(other);
	const channel = sceneChannel(file), asked = [];
	const server = createServer((req, res) => { asked.push(req.url); void channel(req, res, req.url); });
	await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
	const { port } = server.address();
	try {
		assert.equal(await showsScene({ file, port }), true);
		assert.equal(await showsScene({ file: other, port }), false);
		assert.equal(asked.length, 2);
		const preview = clientPreview({ file, port });
		assert.deepEqual(await Promise.all([preview.open(), preview.open(), preview.open()]), [port, port, port]);
		assert.equal(asked.length, 3);
		preview.close();
	} finally {
		channel.close();
		server.close();
		server.closeAllConnections();
	}
	// A server from before this question is asked for its state instead.
	const old = createServer((req, res) => {
		let body = "";
		req.on("data", part => { body += part; }).on("end", () => {
			const known = JSON.parse(body).action === "status";
			res.writeHead(known ? 200 : 400, { "Content-Type": "application/json" });
			res.end(JSON.stringify(known ? { connected: false } : { error: "Unknown scene query." }));
		});
	});
	await new Promise(resolve => old.listen(0, "127.0.0.1", resolve));
	assert.equal(await showsScene({ file, port: old.address().port }), true);
	old.close();
	old.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}

// The view of the editor waits only while somebody waits for a picture of the stage that is mounted, and never for good.
{
	const events = [], timers = [], setTimer = globalThis.setTimeout, clearTimer = globalThis.clearTimeout;
	globalThis.window = { dispatchEvent: event => events.push(event.type) };
	globalThis.setTimeout = (run, ms) => timers.push({ run, ms });
	globalThis.clearTimeout = id => { if (timers[id - 1]) timers[id - 1].run = null; };
	const { awaitPicture, pictureFirst, viewWaits } = await import("../src/scene-node/picture-first.js");
	pictureFirst("a");
	assert.equal(viewWaits(), false);
	const first = awaitPicture("a"), second = awaitPicture("a");
	assert.equal(viewWaits(), false, "the stage before stays live until the new one is mounted");
	pictureFirst("a");
	assert.equal(viewWaits(), true);
	first();
	first();
	assert.equal(viewWaits(), true);
	second();
	assert.equal(viewWaits(), false);
	assert.deepEqual(events, ["cozyclay-render-dirty"]);
	// A picture of a revision whose module never finishes loading is waited for without end. The next stage is not its.
	awaitPicture("stuck");
	pictureFirst("b");
	assert.equal(viewWaits(), false, "nobody waits for a picture of b");
	const third = awaitPicture("b");
	pictureFirst("b");
	assert.equal(viewWaits(), true);
	pictureFirst("c");
	assert.equal(viewWaits(), false, "a newer stage that nobody asked a picture of is shown at once");
	third();
	// An answer that does not come ends the wait when its caller has stopped waiting for it.
	awaitPicture("d");
	pictureFirst("d");
	assert.equal(viewWaits(), true);
	const { run, ms } = timers.at(-1);
	assert.ok(ms >= 10000 && ms <= 15000);
	run();
	assert.equal(viewWaits(), false);
	assert.equal(events.length, 3);
	Object.assign(globalThis, { setTimeout: setTimer, clearTimeout: clearTimer });
	delete globalThis.window;
}

// The usual shaders are built once, on a stage of their own, and stay: their materials are never disposed.
{
	const log = [], materials = new Set();
	const rig = { createExportCapture: () => ({ dispose: () => log.push("dispose"), build(stage, camera, drawn = false) {
		assert.ok(camera.isPerspectiveCamera && stage.environment && stage.children.some(node => node.isDirectionalLight && node.castShadow));
		stage.traverse(node => { if (node.isMesh) { materials.add(node.material); node.material.addEventListener("dispose", () => log.push("material")); } });
		log.push(drawn ? "drawn" : "asked");
	} }) };
	// Somebody uses the page already: nothing holds it up.
	await warmUp(rig, async () => {}, AbortSignal.abort());
	assert.deepEqual(log, []);
	await warmUp(rig, async () => {});
	await warmUp(rig, async () => {});
	assert.deepEqual(log, ["asked", "drawn", "dispose", "asked", "drawn", "dispose"]);
	assert.equal(materials.size, 10);
}

// The noise in the words of its definition: value noise of five octaves on a hashed lattice.
{
	const hash = (x, y, z) => {
		let n = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1440662683);
		n = Math.imul(n ^ (n >>> 13), 1274126177);
		return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
	};
	const ease = t => t * t * (3 - 2 * t), blend = (a, b, t) => a + (b - a) * t;
	const octave = (x, y, z) => {
		const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), u = ease(x - i), v = ease(y - j), w = ease(z - k);
		const row = (b, c) => blend(hash(i, b, c), hash(i + 1, b, c), u), layer = c => blend(row(j, c), row(j + 1, c), v);
		return blend(layer(k), layer(k + 1), w);
	};
	const defined = (x, y = 0, z = 0) => {
		let sum = 0;
		for (let i = 0, part = 0.5; i < 5; i++, part /= 2) { sum += part * octave(x, y, z); x = 2 * x + 17; y = 2 * y + 9; z = 2 * z + 5; }
		return sum / 0.96875;
	};
	const places = [[0], [-3.25], [1e9 + 0.5, 2], [NaN], [Infinity, 1, 1]];
	for (let i = 1; i < 3000; i++) places.push([Math.sin(i) * i, i % 3 ? Math.cos(i) * i : undefined, i % 4 ? Math.sin(i * 2) * 9 : undefined]);
	for (const place of places) assert.ok(Object.is(noise(...place), defined(...place)), "noise(" + place + ")");
}

// Three.js without `new`, from the second time on as from the first.
for (let i = 0; i < 2; i++) {
	assert.deepEqual(T.Vector3(1, 2, 3).toArray(), [1, 2, 3]);
	assert.equal(T.Color, T.Color);
	assert.equal(T.DoubleSide, 2);
	assert.equal(T.nothing, undefined);
	for (const name of ["#8a9", "#88aa99", 0x88aa99, "red"]) {
		const read = new Color(name);
		assert.deepEqual([T.Color(name), new T.Color(name)].map(own => own.toArray()), [read.toArray(), read.toArray()]);
		T.Color(name).set(0, 0, 0); // the next one is not this one
	}
	assert.deepEqual(T.Color(.1, .2, .3).toArray(), [.1, .2, .3]);
	assert.ok(new (class Paint extends T.Color {})("#fff") instanceof Color);
}

// The same light again is the same picture, and its pixels belong to whoever asked.
{
	const asked = { from: [3, 5, 4], size: 0.53, level: 1, haze: 0 }, first = surroundings(asked), middle = first.backdrop.data[4 * 1024 * 100];
	first.backdrop.data.fill(0);
	first.power.fill(0);
	const again = surroundings({ ...asked }), other = surroundings({ ...asked, level: 2 });
	assert.equal(again.backdrop.data[4 * 1024 * 100], middle);
	assert.ok(again.power[0] > 0 && other.power[0] !== again.power[0]);
}
console.log("PASS scene waits");
