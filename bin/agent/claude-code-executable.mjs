// Only the official Claude Code executable can spend a subscription token. Prefer a
// local installation and only load the pinned release when this lane actually runs.
import { accessSync, constants, existsSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { delimiter, isAbsolute, join, resolve } from "node:path";
import { ensureClaudeCode } from "./claude-code-download.mjs";

const require = createRequire(import.meta.url);
let linuxMusl;

export function claudeSdkUrl() {
	const shipped = new URL("../../dist-runtime/claude-agent-sdk/sdk.mjs", import.meta.url);
	return existsSync(shipped) ? shipped : new URL(import.meta.resolve("@anthropic-ai/claude-agent-sdk"));
}

function executable(path) {
	try {
		accessSync(path, constants.X_OK);
		return statSync(path).isFile();
	} catch {
		return false;
	}
}

export async function resolveClaudeCodeExecutable({ env = process.env, platform = process.platform, arch = process.arch, signal } = {}) {
	signal?.throwIfAborted();
	if (env.CLAUDE_CODE_EXECUTABLE) {
		const path = resolve(env.CLAUDE_CODE_EXECUTABLE);
		if (executable(path)) return path;
		throw new Error("CLAUDE_CODE_EXECUTABLE does not point to an executable file.");
	}
	const binary = platform === "win32" ? "claude.exe" : "claude";
	const musl = platform === "linux" && (linuxMusl ??= !process.report?.getReport().header.glibcVersionRuntime);
	const target = `${platform}-${arch}${musl ? "-musl" : ""}`;
	try {
		const path = require.resolve(`@anthropic-ai/claude-agent-sdk-${target}/${binary}`);
		if (executable(path)) return path;
	} catch { /* Optional SDK platform packages are absent from the desktop and npm builds. */ }
	// macOS launches from Finder with a short PATH. The native installer uses ~/.local/bin.
	const home = env.USERPROFILE || env.HOME || homedir();
	for (const dir of [...(env.PATH ?? env.Path ?? "").split(delimiter), join(home, ".local", "bin")]) {
		if (!isAbsolute(dir)) continue;
		const path = join(dir, binary);
		if (executable(path)) return path;
	}
	try {
		return await ensureClaudeCode({ sdk: claudeSdkUrl(), platform: target, env, signal });
	} catch (error) {
		signal?.throwIfAborted();
		throw new Error(`Claude Code unavailable (${error.message}). Retry online or set CLAUDE_CODE_EXECUTABLE to your installation.`, { cause: error });
	}
}
