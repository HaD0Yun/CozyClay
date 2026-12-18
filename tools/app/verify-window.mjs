// The desktop CI job runs this on a fresh hosted machine. Exercise the installed
// shell and its packaged launcher through the same live controller as a user.
import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { promisify } from "node:util";

if (!["darwin", "win32"].includes(process.platform)) throw new Error("A macOS or Windows desktop is required");
const win = process.platform === "win32";
const root = resolve(process.argv[2], ...(win ? [] : ["Contents"]));
const app = join(root, win ? "CozyClay.exe" : "MacOS/cozyclay-app");
const resources = join(root, "Resources");
const runtime = process.argv.includes("--system-node") ? process.execPath : join(resources, "runtime", win ? "node.exe" : "node");
const launcher = join(resources, "studio", "bin", "cozyclay.mjs");
const cwd = await mkdtemp(join(tmpdir(), "cozyclay-window-"));
const server = createServer();
server.listen(0, "127.0.0.1");
await once(server, "listening");
// Give the test its own Studio origin, settings and Windows web view profile.
const env = { ...process.env, [win ? "LOCALAPPDATA" : "HOME"]: cwd, npm_config_offline: "true", COZYCLAY_LIVE_PORT: String(server.address().port) };
await new Promise(resolve => server.close(resolve));

const live = async (...args) => {
	const { stdout } = await promisify(execFile)(runtime, [launcher, "live", ...args], {
		cwd, env, windowsHide: true, timeout: 45_000, maxBuffer: 4 * 1024 * 1024,
	});
	return JSON.parse(stdout);
};
const child = spawn(app, [], { cwd, env, stdio: ["ignore", "inherit", "inherit"] });
await once(child, "spawn");
const closed = once(child, "exit");
try {
	const deadline = Date.now() + 100_000;
	for (;;) {
		assert.equal(child.exitCode, null, "desktop app exited before opening the Studio");
		try {
			const status = await live("status", "--wait", "--timeout", "15000");
			assert.equal(status.editors.length, 1);
			assert.ok(status.selected);
			break;
		} catch (error) {
			// The launcher creates its endpoint after the window and menu exist.
			if (Date.now() >= deadline || ![3, 4, 5].includes(error.code)) throw error;
			await delay(500);
		}
	}
	const scene = await live("describe");
	assert.ok(Array.isArray(scene.characters), "the editor can read the scene");
	const name = "Window check cube";
	const world = { x: 2, y: 0, z: 3 };
	await live("arrange-objects", "--op", JSON.stringify({
		op: "create", source: { kind: "cube" }, name, position: { world },
	}));
	const edited = await live("describe");
	const added = edited.objects.find(o => o.name === name);
	assert.ok(added?.id, "the running Studio accepted and published the new object");
	const project = join(cwd, "desktop.cclayproject");
	await live("save", "--out", project);
	const saved = JSON.parse(await readFile(project, "utf8"));
	assert.equal(saved.app, "cozyclay");
	const active = saved.scenes.scenes.find(s => s.id === saved.scenes.activeSceneId);
	const cube = active.objects.find(o => o.id === added.id);
	assert.equal(cube.name, name);
	// Placement lifts a solid 3 mm off the deck to avoid flicker (studio-support-gap.js).
	assert.deepEqual({ x: cube.x, y: cube.y, z: cube.z }, { ...world, y: 0.003 });
	console.log("PASS the packaged app opened a live editor, added a cube and saved its placement");
} finally {
	if (child.exitCode === null && child.signalCode === null) child.kill();
	await closed;
}
