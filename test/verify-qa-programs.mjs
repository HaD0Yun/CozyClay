import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const directory = mkdtempSync(join(tmpdir(), "cozyclay-qa-programs-"));
const cwd = new URL("..", import.meta.url);
const run = (...args) => spawnSync(process.execPath, ["tools/run-qa.mjs", "--node", ...args], { cwd, encoding: "utf8", timeout: 10000 });
try {
	const fail = join(directory, "verify-fail.mjs");
	const pass = join(directory, "verify-pass.mjs");
	const crash = join(directory, "verify-crash.mjs");
	writeFileSync(fail, "console.error('EARLIER_FAILURE'); process.exitCode = 3;");
	writeFileSync(pass, "console.log('LATER_SUCCESS'); process.exit(0);");
	writeFileSync(crash, "throw new Error('UNCAUGHT_FAILURE');");
	for (const first of [fail, crash]) {
		const combined = run(first, pass);
		assert.equal(combined.status, 1, combined.stdout + combined.stderr);
		assert.ok(combined.stdout.includes(`FAIL ${first} (exit ${first === fail ? 3 : 1})`), combined.stdout);
		assert.ok(combined.stdout.includes(`PASS ${pass} (exit 0)`), "later program still runs and gets its own result");
		assert.match(combined.stderr, first === fail ? /EARLIER_FAILURE/ : /UNCAUGHT_FAILURE/);
		console.log(`PASS combined run attributes ${first === fail ? "exit status" : "uncaught assertion"} failure despite later explicit success`);
	}
	const clean = run(pass, pass);
	assert.equal(clean.status, 0, clean.stderr);
	assert.equal(clean.stdout.split(`PASS ${pass} (exit 0)`).length - 1, 2);
	console.log("PASS clean combined programs each report success");
	const together = run("--jobs=2", fail, pass, crash, pass);
	assert.equal(together.status, 1, "a failure beside a success still fails the run");
	assert.ok(together.stdout.includes(`FAIL ${fail} (exit 3)`) && together.stdout.includes(`FAIL ${crash} (exit 1)`), together.stdout);
	assert.equal(together.stdout.split(`PASS ${pass} (exit 0)`).length - 1, 2, "every program runs once");
	assert.ok(together.stdout.includes(`RUNNING ${fail}\nEARLIER_FAILURE\nFAIL ${fail}`), "a program's output stays in one piece");
	assert.equal(run("--jobs=2", pass, pass).status, 0);
	assert.equal(run("--jobs=0", pass).status, 2);
	console.log("PASS programs side by side keep their own results and output");
	for (const helper of ["test/camera-browser-harness.mjs", "test/english.mjs"]) {
		const refused = run(pass, helper);
		assert.equal(refused.status, 2, refused.stderr);
		assert.ok(refused.stderr.includes(`Not a standalone QA program: ${helper}`));
		assert.doesNotMatch(refused.stdout, /RUNNING/, "preflight rejects helpers before running any program");
	}
	assert.equal(run().status, 2, "empty program list is not a successful run");
	assert.equal(run(join(directory, "verify-missing.mjs")).status, 2, "missing program is rejected");
	console.log("PASS helpers, missing files and empty lists are refused before execution");
} finally {
	rmSync(directory, { recursive: true, force: true });
}
