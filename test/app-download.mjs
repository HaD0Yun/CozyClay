// Exercise the optional subscription component without contacting a provider.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { zstdCompressSync } from "node:zlib";
import { ensureClaudeCode } from "../bin/agent/claude-code-download.mjs";
import { resolveClaudeCodeExecutable } from "../bin/agent/claude-code-executable.mjs";

const digest = bytes => createHash("sha256").update(bytes).digest("hex");

async function exercise(tmp) {
	const sdk = pathToFileURL(join(tmp, "sdk.mjs"));
	const env = { XDG_CACHE_HOME: tmp, CLAUDE_CODE_OAUTH_TOKEN: "private" };
	assert.equal(await resolveClaudeCodeExecutable({ env: { CLAUDE_CODE_EXECUTABLE: process.execPath } }), process.execPath);
	await assert.rejects(resolveClaudeCodeExecutable({ env: { CLAUDE_CODE_EXECUTABLE: tmp } }), /executable file/);
	const platform = "win32-x64", release = { version: "1.2.3" };
	const config = { env, sdk, platform };
	const raw = Buffer.from("test claude executable"), archive = zstdCompressSync(raw);
	async function manifest(suffix, data) {
		const file = { binary: "claude.exe" + suffix, checksum: digest(data), size: data.length };
		const spec = { ...release, platforms: { [platform]: file } };
		await writeFile(join(tmp, "manifest" + suffix + ".json"), JSON.stringify(spec));
	}
	await manifest("", raw);
	await manifest(".zst", archive);
	let count = 0;
	const fetchImpl = async (url, init) => {
		++count;
		assert.equal(url, "https://downloads.claude.ai/claude-code-releases/1.2.3/win32-x64/claude.exe.zst");
		assert.equal(init.redirect, "error");
		assert.equal(init.credentials, "omit");
		assert.equal(init.headers, undefined);
		return new Response(archive);
	};

	await assert.rejects(ensureClaudeCode({ ...config, platform: "win32-ia32", fetchImpl }), /No pinned/);
	await assert.rejects(ensureClaudeCode({ ...config, fetchImpl, signal: AbortSignal.abort() }), { name: "AbortError" });
	assert.equal(count, 0);
	await assert.rejects(ensureClaudeCode({ ...config, fetchImpl: () => new Response(null, { status: 503 }) }), /503/);
	// Reject a different digest even when the length matches, on both sides of decompression.
	await manifest(".zst", Buffer.alloc(archive.length));
	await assert.rejects(ensureClaudeCode({ ...config, fetchImpl }), /integrity/);
	await manifest(".zst", archive);
	await manifest("", Buffer.alloc(raw.length));
	await assert.rejects(ensureClaudeCode({ ...config, fetchImpl }), /integrity/);
	await manifest("", raw);
	const cache = join(tmp, "cozyclay/claude-code/1.2.3-win32-x64");
	assert.deepEqual(await readdir(cache), []);

	count = 0;
	const controller = new AbortController();
	const paused = Promise.withResolvers(), started = Promise.withResolvers();
	const fetchPaused = async (...args) => {
		started.resolve(args[1].signal);
		await paused.promise;
		return fetchImpl(...args);
	};
	const first = ensureClaudeCode({ ...config, fetchImpl: fetchPaused });
	const downloadSignal = await started.promise;
	const second = ensureClaudeCode({ ...config, fetchImpl: fetchPaused, signal: controller.signal });
	const third = ensureClaudeCode({ ...config, fetchImpl: fetchPaused });
	controller.abort();
	await assert.rejects(second, { name: "AbortError" });
	assert.equal(downloadSignal.aborted, false);
	paused.resolve();
	const file = await first;
	assert.equal(await third, file);
	assert.ok((await readFile(file)).equals(raw));
	assert.equal(count, 1);
	assert.equal(await ensureClaudeCode({ ...config, fetchImpl: assert.fail }), file);
	await writeFile(file, Buffer.alloc(raw.length));
	assert.equal(await ensureClaudeCode({ ...config, fetchImpl }), file);
	assert.equal(count, 2);
	assert.deepEqual(await readdir(dirname(file)), ["claude.exe"]);
	assert.ok((await readFile(file)).equals(raw));
}

export async function checkDownload() {
	const tmp = await mkdtemp(join(tmpdir(), "cozyclay-optional-"));
	try {
		await exercise(tmp);
	} finally {
		await rm(tmp, { recursive: true, force: true });
	}
	console.log("PASS optional subscription binary checks both digests, cancellation, offline cache and repair");
}
