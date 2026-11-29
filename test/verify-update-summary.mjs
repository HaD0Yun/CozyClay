#!/usr/bin/env node
// #1438: the update notice's one line, from the GitHub release text.
import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createReleaseSummary, summarizeRelease } from "../bin/update-summary.mjs";

const body = "The AI video reference prompt now says what happens in each shot and when, written by the agent. More text follows.\n\nExport\n\n- Export → ...";
assert.equal(summarizeRelease(body), "The AI video reference prompt now says what happens in each shot and when, written by the agent.");
assert.equal(summarizeRelease("## Heading\n\nShots get **bold** `code` and [a link](https://x.test) (#1395)."), "Shots get bold code and a link.");
assert.equal(summarizeRelease("a".repeat(300)).length, 120, "capped at 120 characters");
assert.ok(summarizeRelease("a".repeat(300)).endsWith("…"));
assert.equal(summarizeRelease("bell\u0007 here."), "bell here.", "control characters are dropped");
assert.equal(summarizeRelease(""), null);
assert.equal(summarizeRelease(null), null);
assert.equal(summarizeRelease("### only a heading"), null);
console.log("PASS summarizeRelease: first sentence, plain text, capped, no control characters");

const dir = mkdtempSync(join(tmpdir(), "cozyclay-summary-"));
try {
	const calls = [];
	const fetchImpl = async (url, init) => {
		calls.push({ url, init });
		return { ok: true, json: async () => ({ body: "New shot timing. Details." }) };
	};
	let summary = createReleaseSummary({ stateDir: dir, fetchImpl, env: {} });
	assert.equal(await summary("3.4.0"), "New shot timing.");
	assert.equal(calls[0].url, "https://api.github.com/repos/HaD0Yun/CozyClay/releases/tags/v3.4.0");
	assert.equal(calls[0].init.credentials, undefined, "no credentials option");
	assert.equal(await summary("3.4.0"), "New shot timing.");
	assert.equal(calls.length, 1, "once per version in a process");
	assert.deepEqual(JSON.parse(readFileSync(join(dir, "update-summary.json"), "utf8")), { version: "3.4.0", summary: "New shot timing." });
	summary = createReleaseSummary({ stateDir: dir, fetchImpl, env: {} });
	assert.equal(await summary("3.4.0"), "New shot timing.");
	assert.equal(calls.length, 1, "and once per version across launches (the cache file)");
	assert.equal(await summary("3.4.0; rm -rf"), null, "only x.y.z");
	assert.equal(calls.length, 1);

	summary = createReleaseSummary({ stateDir: dir, fetchImpl, env: { COZYCLAY_RELEASE_URL: "http://127.0.0.1:1/r/{version}" } });
	await summary("3.5.0");
	assert.equal(calls.at(-1).url, "http://127.0.0.1:1/r/3.5.0", "COZYCLAY_RELEASE_URL points it at a mock");

	const failing = createReleaseSummary({ stateDir: dir, fetchImpl: async () => { throw new Error("offline"); }, env: {} });
	assert.equal(await failing("3.6.0"), null, "offline is null");
	const notOk = createReleaseSummary({ stateDir: dir, fetchImpl: async () => ({ ok: false }), env: {} });
	assert.equal(await notOk("3.6.0"), null, "a 404 is null");

	const readOnly = join(dir, "ro");
	rmSync(readOnly, { recursive: true, force: true });
	chmodSync(dir, 0o500);
	const noDisk = createReleaseSummary({ stateDir: readOnly, fetchImpl, env: {} });
	assert.equal(await noDisk("3.7.0"), "New shot timing.", "a read-only home keeps the answer in memory");
	chmodSync(dir, 0o700);
	console.log("PASS createReleaseSummary: one GitHub GET per version, cached on disk, null on any failure");
} finally {
	chmodSync(dir, 0o700);
	rmSync(dir, { recursive: true, force: true });
}
console.log("all Cozy Clay update-summary checks PASS");
