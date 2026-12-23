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
	console.error("usage: node tools/run-qa.mjs [--scene|--editor|--site] [program.mjs ...] | [--node] <program.mjs> [...]");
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

let child, server;
let stopping = false;
let failures = 0;
const removeSignalCleanup = installSignalCleanup(() => {
	stopping = true;
	return child ? [child] : [];
});
try {
	for (const [index, program] of programs.entries()) {
		if (stopping) break;
		if (scenes) {
			server = await freshScene(index);
			process.env.QA_URL = "http://127.0.0.1:" + server.address().port + "/scene/";
		}
		console.log(`\nRUNNING ${program}`);
		child = spawnOwned(process.execPath, nodeOnly
			? [program]
			: [fileURLToPath(new URL("./qa-browser.mjs", import.meta.url)), "--", process.execPath, program]);
		const { code, signal } = await waitForExit(child);
		if (code !== 0) failures += 1;
		server?.close();
		server?.closeAllConnections();
		console.log(`${code === 0 ? "PASS" : "FAIL"} ${program} (${signal || `exit ${code}`})`);
	}
	if (failures) process.exitCode = 1;
} finally {
	await site?.close();
	server?.close();
	server?.closeAllConnections();
	await terminateOwned(child);
	if (scenes) rmSync(scenes, { recursive: true, force: true });
	removeSignalCleanup();
}
