#!/usr/bin/env node
import { spawn } from "node:child_process";
import { readdirSync } from "node:fs";
import { availableParallelism } from "node:os";
import { sweepVerifyFiles } from "./test-graph.mjs";
import { assignShards, parseShard, readDurations, readSelection, reportDurations, slowestFirst } from "./test-shards.mjs";

// Every suite reserves its own ports and writes under a temp dir, so files
// are independent of each other; running them serially cost CI five minutes
// (#413). `--jobs 1` restores the old interleaved live output for debugging.
// `--shard INDEX/TOTAL` selects a deterministic slice for CI runners, balanced
// by the recorded seconds in tools/test-durations.json (tools/test-shards.mjs).
// Shards are disjoint and together cover the same runnable set as an unsharded
// invocation. `--durations-out PATH` writes each file's wall-clock seconds.
// `--only-from SELECTION.json` (tools/select-tests.mjs) narrows the runnable
// set before sharding; a shard left with no files passes.
function parseArguments(arguments_) {
	const options = { listOnly: false, scope: "all", jobs: Number(process.env.COZYCLAY_TEST_JOBS) || Math.min(availableParallelism(), 8), shard: null, durationsOut: null, onlyFrom: null };
	const valued = { "--scope": "scope", "--jobs": "jobs", "--shard": "shard", "--durations-out": "durationsOut", "--only-from": "onlyFrom" };
	for (let index = 0; index < arguments_.length; index += 1) {
		const argument = arguments_[index];
		if (argument === "--list") options.listOnly = true;
		else if (Object.hasOwn(valued, argument)) options[valued[argument]] = arguments_[(index += 1)] ?? "";
		else throw new Error(`unknown argument: ${argument}`);
	}
	options.jobs = Number(options.jobs);
	if (options.shard !== null) options.shard = parseShard(options.shard);
	if (options.scope !== "all" && options.scope !== "motion") throw new Error(`unknown test scope: ${options.scope}`);
	if (!Number.isInteger(options.jobs) || options.jobs < 1) throw new Error(`--jobs must be a positive integer, got ${options.jobs}`);
	if (options.durationsOut === "" || options.onlyFrom === "") throw new Error("--durations-out and --only-from need a file path");
	return options;
}

// One file per child. With more than one job the output is buffered per file
// and replayed as a block when the file finishes, so PASS/FAIL lines of
// different suites never interleave. Each file's wall-clock seconds land in
// `timings` for --durations-out and the CI step summary.
const timings = new Map();
function run(file, { buffered }) {
	return new Promise((resolve, reject) => {
		const chunks = [];
		const started = performance.now();
		const child = spawn(process.execPath, [file], { stdio: buffered ? ["ignore", "pipe", "pipe"] : "inherit" });
		if (buffered) {
			child.stdout.on("data", (chunk) => chunks.push(chunk));
			child.stderr.on("data", (chunk) => chunks.push(chunk));
		}
		child.once("error", reject);
		child.once("exit", (code, signal) => {
			timings.set(file, (performance.now() - started) / 1000);
			if (buffered) process.stdout.write(`\nRUNNING ${file}\n${Buffer.concat(chunks)}`);
			if (code === 0) resolve();
			else reject(new Error(`${file} failed${signal ? ` with ${signal}` : ` with exit code ${code}`}`));
		});
	});
}

// These suites reserve a port by binding :0, release it, and hand the number
// to a child that binds it again (or an adjacent one). Any concurrent suite
// can take it in between, so they run one at a time after the parallel wave
// instead of by luck. Everything else picks its port inside the process that
// keeps it.
const SERIAL_ONLY = new Set([
	"test/process/verify-package-telemetry.mjs",
	"test/process/verify-mcp-package-isolation.mjs",
	"test/verify-host-contract.mjs",
	"test/verify-update-routes.mjs",
]);

async function runAll(files, jobs) {
	const queue = slowestFirst(files.filter((file) => !SERIAL_ONLY.has(file)), durations);
	let failure = null;
	const worker = async () => {
		while (queue.length > 0 && !failure) {
			const file = queue.shift();
			try {
				await run(file, { buffered: jobs > 1 });
			} catch (error) {
				failure ??= error;
			}
		}
	};
	await Promise.all(Array.from({ length: Math.min(jobs, queue.length) }, worker));
	if (failure) throw failure;
	for (const file of files.filter((file) => SERIAL_ONLY.has(file))) await run(file, { buffered: true });
}

// New verify-*.mjs suites automatically run on the Node shards. Scene QA
// drives a real browser and is executed separately by npm run test:browser.
const { listOnly, scope, jobs, shard, durationsOut, onlyFrom } = parseArguments(process.argv.slice(2));
const durations = readDurations();
const browser = ["mcp", "scene", "test"].flatMap(dir =>
	readdirSync(dir).filter(name => /^qa-.*\.mjs$/.test(name) && !name.endsWith("-harness.mjs"))
		.map(name => dir + "/" + name));
const inventory = [...sweepVerifyFiles(".", "test"), ...sweepVerifyFiles(".", "mcp"), "test/ik/translation-step.mjs", ...browser].sort();
const categories = new Map(inventory.map(file => [file, browser.includes(file) || file.endsWith("-browser.mjs")
	? { kind: "browser", reason: "requires a QA browser" }
	: { kind: "node", reason: "runs directly under Node" }]));

const scoped = inventory.filter((file) => scope === "all" || file.startsWith("test/motion/") || file.startsWith("test/ik/"));
const only = readSelection(onlyFrom);
const runnable = scoped.filter((file) => categories.get(file).kind === "node" && (!only || only.has(file)));
const { files: selected, predicted } = assignShards(runnable, durations, shard?.total ?? 1)[(shard?.current ?? 1) - 1];
const selectedSet = new Set(selected);
console.log(
	`TEST MANIFEST scope=${scope} runnable=${runnable.length} selected=${selected.length} total=${scoped.length} jobs=${jobs}${
		shard ? ` shard=${shard.current}/${shard.total}` : ""
	} predicted=${predicted.toFixed(1)}s`,
);
for (const file of scoped) {
	const { kind, reason } = categories.get(file);
	if (kind === "node" && only && !only.has(file)) console.log(`SKIP node ${file} - not selected by ${onlyFrom}`);
	else if (kind === "node" && shard && !selectedSet.has(file)) console.log(`SHARD node ${file} - assigned to another shard`);
	else console.log(`${kind === "node" ? "RUN" : "EXCLUDE"} ${kind} ${file} - ${reason}`);
}

if (!listOnly) {
	process.on("exit", () => reportDurations(timings, { out: durationsOut, selected: selected.length, predicted }));
	if (jobs === 1) {
		for (const file of selected) {
			console.log(`\nRUNNING ${file}`);
			await run(file, { buffered: false });
		}
	} else {
		await runAll(selected, jobs);
	}
	console.log(`\nPASS ${selected.length} Node verification files${shard ? ` (shard ${shard.current}/${shard.total})` : ""}`);
}
