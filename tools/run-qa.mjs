#!/usr/bin/env node
// Standalone programs are not test-runner modules. Each needs its own process
// and, for browser QA, a fresh profile/page lifetime (including storage).
import { installSignalCleanup, spawnOwned, terminateOwned, waitForExit } from "./process-supervisor.mjs";
import { copyFileSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { serveScene } from "../bin/scene/serve.mjs";

const programs = process.argv.slice(2);
// How many programs run at the same time. Each has its own server, browser and profile.
const jobsAt = programs.findIndex(argument => argument.startsWith("--jobs="));
const jobs = jobsAt < 0 ? 1 : Number(programs.splice(jobsAt, 1)[0].slice("--jobs=".length));
if (!Number.isInteger(jobs) || jobs < 1) {
	console.error("--jobs needs a whole number from 1");
	process.exit(2);
}
// --shard=I/N: every Nth program of the list, starting at the Ith. All N shards together run each program once.
const shardAt = programs.findIndex(argument => argument.startsWith("--shard="));
const shard = shardAt < 0 ? [1, 1] : programs.splice(shardAt, 1)[0].slice("--shard=".length).split("/").map(Number);
if (shard.length !== 2 || !shard.every(Number.isInteger) || shard[0] < 1 || shard[0] > shard[1]) {
	console.error("--shard needs I/N, from 1/N to N/N");
	process.exit(2);
}
const nodeOnly = programs[0] === "--node";
if (nodeOnly) programs.shift();
const mode = programs[0];
const sceneQA = mode === "--scene" || mode === "--editor";
const siteQA = mode === "--site";
if (sceneQA || siteQA) {
	programs.shift();
	if (!programs.length) {
		if (siteQA) programs.push("test/verify-install-browser.mjs");
		else {
			for (const dir of mode === "--editor" ? ["scene", "test"] : ["scene", "test", "mcp"]) {
				const suites = readdirSync(dir).filter(name => dir === "test"
					? name.endsWith("-browser.mjs") && name !== "verify-install-browser.mjs"
					: /^qa-.*\.mjs$/.test(name) && !name.endsWith("-harness.mjs"));
				programs.push(...suites.sort().map(name => dir + "/" + name));
			}
		}
	}
}
if (!programs.length || programs.some((program) => program.startsWith("-"))) {
	console.error("usage: node tools/run-qa.mjs [--jobs=N] [--shard=I/N] [--scene|--editor|--site] [program.mjs ...] | [--node] <program.mjs> [...]");
	process.exit(2);
}
// Validate the entire list before opening a browser or starting a server.
for (const program of programs) {
	const suite = /^(?:verify(?:-.+)?|qa-.+)\.mjs$/.test(basename(program)) && !program.endsWith("-harness.mjs");
	if (!suite || !statSync(program, { throwIfNoEntry: false })?.isFile()) {
		console.error("Not a standalone QA program: " + program);
		process.exit(2);
	}
}
programs.splice(0, programs.length, ...programs.filter((_, index) => index % shard[1] === shard[0] - 1));
// Hand edits are kept beside a scene's file, so each program gets a copy of the scene that no other program edited.
const scenes = sceneQA && !process.env.QA_URL ? mkdtempSync(join(tmpdir(), "cozyclay-qa-scene-")) : null;
async function freshScene(index) {
	const given = process.env.QA_SCENE_FILE;
	const file = given ? join(mkdtempSync(join(scenes, index + "-")), basename(given)) : resolve("scene/content.js");
	if (given) copyFileSync(given, file);
	return serveScene({ port: 0, file });
}
const site = siteQA && !process.env.QA_URL
	? await (await import("vite")).preview({ preview: { host: "127.0.0.1", port: 0, open: false } })
	: null;
if (site) process.env.QA_URL = site.resolvedUrls.local[0];

// These time a gesture against the clock, which a second browser on the machine would disturb: they run last, one by one.
const ALONE = new Set(["scene/qa-wheel-number.mjs"]);
const running = new Set();
let stopping = false;
let failures = 0;
const removeSignalCleanup = installSignalCleanup(() => {
	stopping = true;
	return [...running];
});
async function run(program, index) {
	const server = scenes ? await freshScene(index) : null;
	const env = server ? { ...process.env, QA_URL: "http://127.0.0.1:" + server.address().port + "/scene/" } : process.env;
	let child;
	try {
		if (stopping) return;
		// Side by side, a program's output is shown in one piece once it is over.
		const together = jobs > 1, output = [];
		if (!together) console.log(`\nRUNNING ${program}`);
		const started = Date.now();
		child = spawnOwned(process.execPath, nodeOnly
			? [program]
			: [fileURLToPath(new URL("./qa-browser.mjs", import.meta.url)), "--", process.execPath, program],
		{ env, stdio: together ? ["ignore", "pipe", "pipe"] : "inherit" });
		running.add(child);
		const read = [child.stdout, child.stderr].filter(Boolean).map(stream => {
			stream.on("data", chunk => output.push(chunk));
			return new Promise(resolve => stream.once("close", resolve));
		});
		const { code, signal } = await waitForExit(child);
		if (together) {
			// A process left behind may hold the pipe open; what it says later belongs to nobody.
			await Promise.race([Promise.all(read), new Promise(resolve => setTimeout(resolve, 1000).unref())]);
			process.stdout.write(`\nRUNNING ${program}\n${Buffer.concat(output)}`);
		}
		if (code !== 0) failures += 1;
		console.log(`${code === 0 ? "PASS" : "FAIL"} ${program} (${signal || `exit ${code}`})${together ? ` ${Math.round((Date.now() - started) / 1000)} s` : ""}`);
	} finally {
		await terminateOwned(child);
		running.delete(child);
		server?.close();
		server?.closeAllConnections();
	}
}
try {
	const all = [...programs.entries()], alone = jobs > 1 ? all.filter(([, program]) => ALONE.has(program)) : [];
	const queue = all.filter(entry => !alone.includes(entry));
	const work = async list => { while (!stopping && list.length) { const [index, program] = list.shift(); await run(program, index); } };
	await Promise.all(Array.from({ length: jobs }, () => work(queue)));
	await work(alone);
	if (failures) process.exitCode = 1;
} finally {
	await Promise.allSettled([...running].map(child => terminateOwned(child)));
	await site?.close();
	if (scenes) rmSync(scenes, { recursive: true, force: true });
	removeSignalCleanup();
}
