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
const runtime = join(resources, "runtime", win ? "node.exe" : "node");
const launcher = join(resources, "studio", "bin", "cozyclay.mjs");
const cwd = await mkdtemp(join(tmpdir(), "cozyclay-window-"));
const server = createServer();
server.listen(0, "127.0.0.1");
await once(server, "listening");
const env = { ...process.env, COZYCLAY_LIVE_PORT: String(server.address().port) };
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
	const project = join(cwd, "desktop.cclayproject");
	await live("save", "--out", project);
	const saved = JSON.parse(await readFile(project, "utf8"));
	assert.equal(saved.app, "cozyclay");
	assert.ok(saved.scenes.scenes.some(s => s.id === saved.scenes.activeSceneId));
	console.log("PASS the packaged app opened a live editor and saved its active scene");
} finally {
	if (child.exitCode === null && child.signalCode === null) child.kill();
	await closed;
}
