/**
 * How this copy of CozyClay was installed and started, and the one instruction
 * that updates it (#1413).
 *
 * Install kinds the launcher can really tell apart:
 *   clone   a source checkout (.git in the package root)        git pull
 *   npx     a package in the npx cache (_npx in its path)       npx cozyclay@latest
 *   global  the package `npm root -g` names                     npm install -g cozyclay@latest
 *   local   <project>/node_modules/cozyclay, listed by the
 *           project's package.json                              npm update cozyclay (in that project)
 *   other   anything else (other runners, packaged copies)      start it again the way it was installed, @latest
 *
 * The host is how the launch was started: `--via installer` (the installers
 * and the desktop app), `--via store` (the store package), COZYCLAY_DESKTOP=1
 * (the desktop app), else none. A host start has no terminal command that
 * works, so it gets "open it again" or "update in the store" instead.
 *
 * Telemetry keeps its own closed installKind (telemetryKindOf), mapped the way
 * it always was, so no analytics contract changes here.
 */
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { posix, win32 } from "node:path";
import { isGlobalPackage } from "./update-install.mjs";

export const INSTALL_KINDS = Object.freeze(["clone", "npx", "global", "local", "other"]);
export const HOSTS = Object.freeze(["none", "installer", "desktop", "store"]);

const pathsOf = (platform) => (platform === "win32" ? win32 : posix);
const inNpxCache = (pkgRoot) => /[\\/]_npx[\\/]/.test(pkgRoot);

/** The telemetry installKind, {npx, global, clone}: the mapping launches have always sent. */
export function telemetryKindOf(pkgRoot, env = process.env, clone = existsSync(`${pkgRoot}/.git`)) {
	if (clone) return "clone";
	return env.npm_config_global === "true" || (/[\\/]node_modules[\\/]/.test(pkgRoot) && !inNpxCache(pkgRoot)) ? "global" : "npx";
}

/** The kind a telemetry installKind stands for, when nothing finer is known. */
export const installKindFromTelemetry = (kind) => (kind === "clone" || kind === "npx" ? kind : "global");

function same(a, b) {
	try { return realpathSync(a) === realpathSync(b); } catch { return a === b; }
}

// npm's global folders for this Node and npm, found without running npm.
function cheapGlobalRoots(env, platform, execPath) {
	const p = pathsOf(platform);
	const prefixes = [env.npm_config_global_prefix, env.npm_config_prefix].filter(Boolean);
	const roots = prefixes.map((prefix) => (platform === "win32" ? p.join(prefix, "node_modules") : p.join(prefix, "lib", "node_modules")));
	if (platform === "win32") {
		roots.push(p.join(p.dirname(execPath), "node_modules"));
		if (env.APPDATA) roots.push(p.join(env.APPDATA, "npm", "node_modules"));
	} else roots.push(p.join(p.dirname(p.dirname(execPath)), "lib", "node_modules"));
	return roots;
}

function listsCozyclay(projectDir, read) {
	try {
		const manifest = JSON.parse(read(projectDir));
		return ["dependencies", "devDependencies", "optionalDependencies"].some((key) => typeof manifest?.[key]?.cozyclay === "string");
	} catch {
		return false;
	}
}

/**
 * The install kind from the path and the environment alone: no npm, no
 * network, a few file reads. "other" may still be a global install under a
 * prefix this cannot guess; resolveInstallKind asks npm about that one.
 */
export function installKindOf(pkgRoot, {
	env = process.env, platform = process.platform, execPath = process.execPath,
	exists = existsSync, read = (dir) => readFileSync(pathsOf(platform).join(dir, "package.json"), "utf8"),
} = {}) {
	const p = pathsOf(platform);
	if (exists(p.join(pkgRoot, ".git"))) return "clone";
	if (inNpxCache(pkgRoot)) return "npx";
	if (env.npm_config_global === "true") return "global";
	if (cheapGlobalRoots(env, platform, execPath).some((root) => same(p.join(root, "cozyclay"), pkgRoot))) return "global";
	const parent = p.dirname(pkgRoot);
	if (p.basename(parent) === "node_modules" && listsCozyclay(p.dirname(parent), read)) return "local";
	return "other";
}

const resolved = new Map();

/**
 * installKindOf, and for "other" inside a node_modules folder, one
 * `npm root -g` to tell a global install under a custom prefix. Off the launch
 * path; a failed npm answer is not kept, so the next call asks again.
 */
export async function resolveInstallKind(pkgRoot, options = {}) {
	if (resolved.has(pkgRoot)) return resolved.get(pkgRoot);
	const kind = installKindOf(pkgRoot, options);
	if (kind !== "other" || !/[\\/]node_modules[\\/]/.test(pkgRoot)) {
		resolved.set(pkgRoot, kind);
		return kind;
	}
	const global = await (options.isGlobal ?? isGlobalPackage)(pkgRoot);
	if (global === null) return kind;
	const answer = global ? "global" : kind;
	resolved.set(pkgRoot, answer);
	return answer;
}

/** The host from this launch's argv and env: desktop, installer, store or none. */
export function launchHostOf(argv = process.argv.slice(2), env = process.env) {
	if (env.COZYCLAY_DESKTOP === "1") return "desktop";
	let via = null;
	for (let i = 0; i < argv.length; i += 1) {
		if (argv[i] === "--via") via = argv[i + 1];
		else if (argv[i]?.startsWith("--via=")) via = argv[i].slice(6);
	}
	via = String(via ?? "").trim().toLowerCase();
	return via === "installer" || via === "store" ? via : "none";
}

const COMMANDS = { clone: "git pull", npx: "npx cozyclay@latest", global: "npm install -g cozyclay@latest", local: "npm update cozyclay" };

/** The terminal command that updates this launch, or null when there is none to run (a host start, other). */
export function updateCommandOf(install, host = "none") {
	return host === "none" ? COMMANDS[install] ?? null : null;
}

/** The launch line printed when a newer release exists. */
export function launchNotice(latest, current, install, host = "none") {
	const head = `cozyclay ${latest} is available (you have ${current}).`;
	if (host === "installer" || host === "desktop") return `${head} Close CozyClay and open it again to get it.`;
	if (host === "store") return `${head} Update CozyClay in the store you installed it from.`;
	if (install === "local") return `${head} In the project folder that has CozyClay installed, run: npm update cozyclay`;
	const command = updateCommandOf(install, host);
	if (!command) return `${head} Start CozyClay again the way you installed it, with cozyclay@latest in place of cozyclay.`;
	return install === "npx" ? `${head} Quit this one, then run: ${command}` : `${head} Run: ${command}`;
}
