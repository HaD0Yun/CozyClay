// Locating (and, on the user's sign-in click, fetching) Google's official antigravity-acp binary
// for the google-antigravity lane. CozyClay never bundles it (its license is proprietary,
// https://antigravity.google/terms): the archive comes from the ACP Registry's own entry
// (https://github.com/agentclientprotocol/registry, served from cdn.agentclientprotocol.com), is
// downloaded from Google's official release host as published, checked against the registry's
// sha256, unpacked unmodified into CozyClay's cache, and run as-is — what Zed and JetBrains do
// with the same entry. Order: ANTIGRAVITY_ACP_EXECUTABLE, then the recorded or pinned cached download.
import { createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { promisify } from "node:util";

const REGISTRY_URL = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
const REGISTRY_AGENT_ID = "antigravity-acp";
const INSTALLED_FILE = "installed.json";
// The registry entry as of 1.5.29: the fallback when the registry cannot be read.
export const PINNED_ENTRY = Object.freeze({
	version: "1.5.29",
	binary: {
		"darwin-aarch64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/darwin-arm/cli_mac_arm64.tar.gz", cmd: "./antigravity", args: ["acp", "--process-per-session"], sha256: "66fd36a9d337ab7328d1c5fc617724c2bc1e4cd42918c4cb59dcaa8e4c26e664" },
		"darwin-x86_64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/darwin-x64/cli_mac_x64.tar.gz", cmd: "./antigravity", args: ["acp", "--process-per-session"], sha256: "3a7daf4897fca675e52cba96a81a94feb8f62d78812b22c27d80621f3acecf5d" },
		"linux-x86_64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/linux-x64/cli_linux_x64.tar.gz", cmd: "./antigravity", args: ["acp", "--process-per-session"], sha256: "617ab53be8c77ad6c496ca9d3d108f569612b82785d639c69c45b0075b263555" },
		"linux-aarch64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/linux-arm/cli_linux_arm64.tar.gz", cmd: "./antigravity", args: ["acp", "--process-per-session"], sha256: "b9669b72775e0fe604ae71389b2b4fd34bf4a0dc8ed4edae7806349a677a6a20" },
		"windows-x86_64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/windows-x64/cli_windows_x64.exe", cmd: "./cli_windows_x64.exe", args: ["acp", "--process-per-session"], sha256: "1e6bc614f11310a6c6e9c6d643d3309f071d7d9f099e7e24c9007f0fea59e88c" },
		"windows-aarch64": { archive: "https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29-4984632496750592/windows-arm/cli_windows_arm64.exe", cmd: "./cli_windows_arm64.exe", args: ["acp", "--process-per-session"], sha256: "be5ea15ffb58c82f7f59ee028b0d59bde28e9ef18287671c6325810d4573fb59" },
	},
});
// Keep previously cached 1.5.2 installs working without forcing a re-download or re-login.
const LEGACY_ENTRIES = Object.freeze([
	{
		version: "1.5.2",
		binary: {
			"darwin-aarch64": { cmd: "./agy_acp_server.par" },
			"darwin-x86_64": { cmd: "./agy_acp_server.par" },
			"linux-x86_64": { cmd: "./agy_acp_server.par", args: ["--uid="] },
			"linux-aarch64": { cmd: "./agy_acp_server.par", args: ["--uid="] },
			"windows-x86_64": { cmd: "./agy_acp_server.exe" },
			"windows-aarch64": { cmd: "./agy_acp_server.exe" },
		},
	},
]);

// Only Google's official Antigravity download hosts and path prefixes are accepted.
function isOfficialArchive(rawUrl) {
	try {
		const parsed = new URL(rawUrl);
		if (parsed.protocol !== "https:" || parsed.port !== "" || parsed.username !== "" || parsed.password !== "") return false;
		if (parsed.hostname === "dl.google.com") return parsed.pathname.startsWith("/agy-extensions/releases/");
		if (parsed.hostname === "storage.googleapis.com") return parsed.pathname.startsWith("/antigravity-public/antigravity-cli/");
		return false;
	} catch { return false; }
}

/** The registry's platform key for this machine ("darwin-aarch64", "windows-x86_64", ...). */
export function platformKey(platform = process.platform, arch = process.arch) {
	const os = platform === "win32" ? "windows" : platform;
	const cpu = arch === "arm64" ? "aarch64" : arch === "x64" ? "x86_64" : arch;
	return `${os}-${cpu}`;
}

function cacheRoot(env = process.env) {
	return join(env.XDG_CACHE_HOME || env.LOCALAPPDATA || join(homedir(), ".cache"), "cozyclay", "antigravity-acp");
}

const isFile = (path) => { try { return statSync(path).isFile(); } catch { return false; } };
const targetOf = (entry, key) => entry?.binary?.[key];
const installDir = (env, version, key) => join(cacheRoot(env), `${version}-${key}`);
const installedMetaPath = (env) => join(cacheRoot(env), INSTALLED_FILE);
const safeSegment = (value) => typeof value === "string" && value.length > 0 && !/[/\\]|\.\./.test(value);
const normalizeArgs = (args) => (Array.isArray(args) ? args.filter((item) => typeof item === "string") : []);

function commandPath(dir, cmd) {
	if (typeof cmd !== "string" || !cmd.trim()) return null;
	const resolved = resolve(dir, cmd);
	const rel = relative(dir, resolved);
	if (!rel || rel.startsWith("..") || isAbsolute(rel)) return null;
	return resolved;
}

function readInstalled(env, key) {
	try {
		const meta = JSON.parse(readFileSync(installedMetaPath(env), "utf8"));
		const record = meta?.[key];
		if (!record || !safeSegment(record.version)) return null;
		const path = commandPath(installDir(env, record.version, key), record.cmd);
		if (!path) return null;
		return { path, args: normalizeArgs(record.args), version: record.version };
	} catch { return null; }
}

function writeInstalled(env, key, { version, cmd, args }) {
	if (!safeSegment(version) || !commandPath(installDir(env, version, key), cmd)) return;
	let meta = {};
	try {
		const parsed = JSON.parse(readFileSync(installedMetaPath(env), "utf8"));
		if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) meta = parsed;
	} catch { /* fresh metadata */ }
	meta[key] = { version, cmd, args: normalizeArgs(args) };
	mkdirSync(cacheRoot(env), { recursive: true });
	writeFileSync(installedMetaPath(env), `${JSON.stringify(meta, null, 2)}\n`);
}

/** `{ command, args, source }` for a usable binary, or `{ command: undefined, tried }`. Never downloads. */
export function locateAntigravityAcp({ env = process.env, platform = process.platform, arch = process.arch, entry } = {}) {
	const tried = [];
	const override = env.ANTIGRAVITY_ACP_EXECUTABLE;
	if (override) {
		const path = isAbsolute(override) ? override : join(process.cwd(), override);
		tried.push(path);
		if (isFile(path)) return { command: path, args: [], source: "override", tried };
	}
	const key = platformKey(platform, arch);
	if (!entry) {
		const recorded = readInstalled(env, key);
		if (recorded) {
			tried.push(recorded.path);
			if (isFile(recorded.path)) return { command: recorded.path, args: recorded.args, source: "cache", version: recorded.version, tried };
		}
	}
	const candidates = entry ? [entry] : [PINNED_ENTRY, ...LEGACY_ENTRIES];
	let supported = false;
	for (const candidate of candidates) {
		const target = targetOf(candidate, key);
		if (!target || !safeSegment(candidate.version)) continue;
		supported = true;
		const path = commandPath(installDir(env, candidate.version, key), target.cmd);
		if (!path) continue;
		tried.push(path);
		if (isFile(path)) return { command: path, args: normalizeArgs(target.args), source: "cache", version: candidate.version, tried };
	}
	return { command: undefined, tried, supported };
}

/** The live registry entry for antigravity-acp, or the pinned one when the registry is unreachable. */
async function registryEntry({ fetch = globalThis.fetch } = {}) {
	try {
		const response = await fetch(REGISTRY_URL);
		if (!response.ok) return PINNED_ENTRY;
		const body = await response.json();
		const agent = (Array.isArray(body?.agents) ? body.agents : []).find((item) => item?.id === REGISTRY_AGENT_ID);
		return agent?.distribution?.binary && agent.version ? { version: agent.version, binary: agent.distribution.binary } : PINNED_ENTRY;
	} catch { return PINNED_ENTRY; }
}

function archiveKind(url) {
	const pathname = new URL(url).pathname.toLowerCase();
	if (pathname.endsWith(".tar.gz") || pathname.endsWith(".tgz")) return "tar.gz";
	if (pathname.endsWith(".zip")) return "zip";
	return "raw";
}

/**
 * Resolves the binary, downloading the official archive first when none is present. `notify`
 * gets progress lines for the sign-in card. Throws (code ANTIGRAVITY_UNSUPPORTED / ANTIGRAVITY_INSTALL)
 * with what the user can do instead.
 */
export async function ensureAntigravityAcp({ env = process.env, platform = process.platform, arch = process.arch, fetch = globalThis.fetch, notify = () => {}, unzip = defaultUnzip } = {}) {
	const existing = locateAntigravityAcp({ env, platform, arch });
	if (existing.command) return existing;
	const entry = await registryEntry({ fetch });
	const key = platformKey(platform, arch);
	const cached = locateAntigravityAcp({ env, platform, arch, entry });
	if (cached.command) {
		const target = targetOf(entry, key);
		if (target) writeInstalled(env, key, { version: entry.version, cmd: target.cmd, args: target.args });
		return cached;
	}
	const target = targetOf(entry, key);
	if (!target) throw Object.assign(new Error(`Google publishes no Antigravity agent for ${key}. Install it yourself and set ANTIGRAVITY_ACP_EXECUTABLE to its path.`), { code: "ANTIGRAVITY_UNSUPPORTED" });
	if (!safeSegment(entry.version)) throw Object.assign(new Error("The registry named an invalid Antigravity agent version; CozyClay refuses it."), { code: "ANTIGRAVITY_INSTALL" });
	if (!isOfficialArchive(target.archive)) throw Object.assign(new Error("The registry named a download outside Google's official Antigravity hosts; CozyClay refuses it."), { code: "ANTIGRAVITY_INSTALL" });
	const dir = installDir(env, entry.version, key);
	const command = commandPath(dir, target.cmd);
	if (!command) throw Object.assign(new Error("The registry named an invalid Antigravity executable path; CozyClay refuses it."), { code: "ANTIGRAVITY_INSTALL" });
	notify({ type: "progress", message: `Downloading Google's Antigravity agent ${entry.version}…` });
	const response = await fetch(target.archive);
	if (!response.ok) throw Object.assign(new Error(`The Antigravity agent download failed (HTTP ${response.status}).`), { code: "ANTIGRAVITY_INSTALL" });
	const bytes = Buffer.from(await response.arrayBuffer());
	const digest = createHash("sha256").update(bytes).digest("hex");
	if (target.sha256 && digest !== target.sha256) throw Object.assign(new Error("The Antigravity agent download did not match the registry's checksum; nothing was installed."), { code: "ANTIGRAVITY_INSTALL" });
	rmSync(dir, { recursive: true, force: true });
	mkdirSync(dir, { recursive: true });
	const kind = archiveKind(target.archive);
	if (kind === "raw") {
		mkdirSync(dirname(command), { recursive: true });
		writeFileSync(command, bytes);
	} else {
		const archive = join(dir, kind === "tar.gz" ? "download.tar.gz" : "download.zip");
		writeFileSync(archive, bytes);
		try {
			await unzip(archive, dir, platform, kind);
		} finally { rmSync(archive, { force: true }); }
	}
	if (!existsSync(command)) throw Object.assign(new Error("The Antigravity agent archive did not contain its program."), { code: "ANTIGRAVITY_INSTALL" });
	if (platform !== "win32") chmodSync(command, 0o755);
	writeInstalled(env, key, { version: entry.version, cmd: target.cmd, args: target.args });
	notify({ type: "progress", message: "Antigravity agent ready." });
	return { command, args: normalizeArgs(target.args), source: "cache", version: entry.version, tried: [command] };
}

async function defaultUnzip(archive, dir, platform, kind = "zip") {
	const run = promisify(execFile);
	if (kind === "tar.gz") { await run("tar", ["-xzf", archive, "-C", dir]); return; }
	// Windows 10+ ships bsdtar as tar.exe, which reads zip; macOS and Linux have unzip.
	if (platform === "win32") await run("tar", ["-xf", archive, "-C", dir]);
	else await run("unzip", ["-oq", archive, "-d", dir]);
}
