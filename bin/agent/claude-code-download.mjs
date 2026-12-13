// Only an authenticated subscription request without a local Claude Code needs a download.
// Both sizes and digests come from the locked SDK, never from the download server.
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { chmod, lstat, mkdir, mkdtemp, readFile, rename, rm } from "node:fs/promises";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import { Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { createZstdDecompress } from "node:zlib";

const downloads = new Map();
const verified = new Map();

async function release(sdk, platform) {
	const manifest = async name => JSON.parse(await readFile(new URL(name, sdk), "utf8"));
	const [raw, zstd] = await Promise.all([manifest("manifest.json"), manifest("manifest.zst.json")]);
	const { version } = raw;
	const binary = platform.startsWith("win32-") ? "claude.exe" : "claude";
	const file = raw.platforms[platform], archive = zstd.platforms[platform];
	const valid = (entry, name) => entry?.binary === name && Number.isSafeInteger(entry.size)
		&& entry.size > 0 && /^[0-9a-f]{64}$/.test(entry.checksum);
	if (!/^\d+\.\d+\.\d+$/.test(version) || zstd.version !== version || !/^(darwin|linux|win32)-(x64|arm64)(-musl)?$/.test(platform)
		|| !valid(file, binary) || !valid(archive, binary + ".zst")) throw new Error(`No pinned Claude Code release for ${platform}`);
	return { version, file, archive, url: `https://downloads.claude.ai/claude-code-releases/${version}/${platform}/${archive.binary}` };
}

function checkBytes({ size, checksum, binary }) {
	const hash = createHash("sha256");
	let seen = 0;
	const mismatch = () => new Error(`Claude Code ${binary} failed integrity verification`);
	return new Transform({
		transform(chunk, _, next) {
			seen += chunk.length;
			if (seen > size) return next(mismatch());
			hash.update(chunk);
			next(null, chunk);
		},
		flush(next) { next(seen === size && hash.digest("hex") === checksum ? null : mismatch()); },
	});
}

async function cached(path, file, signal) {
	const stat = await lstat(path, { bigint: true }).catch(error => {
		if (error.code !== "ENOENT") throw error;
	});
	if (!stat?.isFile() || Number(stat.size) !== file.size) return false;
	const key = `${stat.dev}:${stat.ino}:${stat.mtimeNs}:${stat.ctimeNs}:${file.checksum}`;
	if (verified.get(path) === key) return true;
	const hash = createHash("sha256");
	for await (const data of createReadStream(path, { signal })) hash.update(data);
	if (hash.digest("hex") !== file.checksum) return false;
	verified.set(path, key);
	return true;
}

async function install(dir, path, { file, archive, url }, fetchImpl, signal) {
	if (await cached(path, file, signal)) return path;
	await mkdir(dir, { recursive: true, mode: 0o700 });
	const tmp = await mkdtemp(join(dir, ".install-"));
	const output = join(tmp, file.binary);
	try {
		const response = await fetchImpl(url, { signal, redirect: "error", credentials: "omit" });
		if (!response.ok || !response.body) throw new Error(`Claude Code download returned HTTP ${response.status}`);
		await pipeline(response.body, checkBytes(archive), createZstdDecompress(), checkBytes(file),
			createWriteStream(output, { flags: "wx", mode: 0o600 }), { signal });
		signal.throwIfAborted();
		await chmod(output, 0o700);
		try {
			await rename(output, path);
		} catch (error) {
			// Another Studio process can have published and started this exact file on Windows.
			if (!await cached(path, file, signal)) throw error;
		}
		return path;
	} finally {
		await rm(tmp, { recursive: true, force: true });
	}
}

// A motion writer and the main agent can start together. Abort the transfer only
// after the last still-interested caller leaves.
export async function ensureClaudeCode({ sdk, platform, env = process.env, fetchImpl = fetch, signal }) {
	signal?.throwIfAborted();
	const spec = await release(sdk, platform);
	const base = [env.XDG_CACHE_HOME, env.LOCALAPPDATA].find(dir => dir && isAbsolute(dir)) ?? join(homedir(), ".cache");
	const dir = join(base, "cozyclay", "claude-code", `${spec.version}-${platform}`);
	const path = join(dir, spec.file.binary);
	signal?.throwIfAborted();
	let task = downloads.get(path);
	if (!task) {
		const controller = new AbortController();
		const deadline = AbortSignal.any([controller.signal, AbortSignal.timeout(300_000)]);
		task = { controller, clients: 0, result: install(dir, path, spec, fetchImpl, deadline) };
		downloads.set(path, task);
	}
	task.clients++;
	let abort;
	try {
		if (!signal) return await task.result;
		const cancelled = new Promise((_, reject) => {
			abort = () => reject(signal.reason);
			signal.addEventListener("abort", abort, { once: true });
		});
		return await Promise.race([task.result, cancelled]);
	} finally {
		if (abort) signal.removeEventListener("abort", abort);
		if (--task.clients === 0) {
			downloads.delete(path);
			task.controller.abort();
		}
	}
}
