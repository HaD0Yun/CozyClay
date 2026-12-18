// Shared layout for macOS Contents/Resources and the Windows portable app's Resources folder.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, realpathSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { dependencies, hostTarget, writeNotices } from "./notices.mjs";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

function npm(args, cwd = ROOT) {
	const options = { cwd, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 };
	// npm.cmd isn't an executable. npm run supplies the CLI file on all platforms.
	if (process.env.npm_execpath) return execFileSync(process.execPath, [process.env.npm_execpath, ...args], options);
	return execFileSync("npm", args, { ...options, shell: process.platform === "win32" });
}

export function inputs() {
	const arg = name => {
		const i = process.argv.indexOf(name);
		if (i < 2) return undefined;
		if (!process.argv[i + 1] || process.argv[i + 1].startsWith("--")) throw new Error(`Missing value for ${name}`);
		return process.argv[i + 1];
	};
	const suffix = process.platform === "win32" ? ".exe" : "";
	const release = (project, name) => join(process.env.CARGO_TARGET_DIR || join(ROOT, "native", project, "target"), "release", name + suffix);
	const appBinary = resolve(arg("--app") ?? release("app", "cozyclay-app"));
	const override = arg("--kernel") ?? process.env.COZYCLAY_KERNEL_BIN;
	const kernelBinary = override ? resolve(override) : null;
	for (const file of [appBinary, kernelBinary, join(ROOT, "dist", "app", "index.html")]) {
		if (file && !existsSync(file)) throw new Error(`Missing ${file}. Run npm run build:app first.`);
	}
	const systemNode = process.argv.includes("--system-node");
	const out = resolve(arg("--out") ?? join(ROOT, "dist-app", systemNode ? "system-node" : ""));
	return { appBinary, kernelBinary, systemNode, out, target: hostTarget(ROOT) };
}

function copyStudio(studio, target) {
	const packed = JSON.parse(npm(["pack", "--dry-run", "--json", "--ignore-scripts"]))[0];
	// The app opens /app/ and /workflow/. Leave the marketing pages and demo
	// posters on the website. Vite already compiled the panels and styles.
	const files = packed.files.filter(({ path }) => {
		if (/^(tools\/|src\/site\/|src\/.+\.(?:jsx|css)$)/.test(path)) return false;
		if (!path.startsWith("dist/")) return true;
		return /^dist\/(?:(?:app|workflow|assets|privacy|icons|fonts|tutorial|models|thumbs|scenes)\/|favicon\.ico$|sw\.js$|manifest\.webmanifest$|site\.css$)/.test(path);
	});
	const compress = [];
	for (const { path, size } of files) {
		const dest = join(studio, path);
		mkdirSync(dirname(dest), { recursive: true });
		const asset = /^dist\/(assets|tutorial)\/.+\.(wasm|[cm]?js|css|cclayproject)$/.test(path) || /^src\/kernel\/.+\.wasm$/.test(path);
		if (asset && size > 16_384) compress.push(path);
		else copyFileSync(join(ROOT, path), dest);
	}
	// Start from the release locks in an isolated staging area. No npm or writable
	// installation folder is needed when the app runs.
	const cpu = { aarch64: "arm64", x86_64: "x64", i686: "ia32" }[target.split("-")[0]];
	const os = target.includes("-windows-") ? "win32" : "darwin";
	if (!cpu) throw new Error(`Unsupported CPU for ${target}`);
	const install = ["ci", "--ignore-scripts", "--omit=dev", "--no-audit", "--no-fund", "--prefer-offline", `--os=${os}`, `--cpu=${cpu}`];
	const deps = mkdtempSync(join(tmpdir(), "cozyclay-deps-"));
	try {
		for (const [from, to] of [[ROOT, deps], [join(ROOT, "mcp/runtime"), join(deps, "mcp")]]) {
			mkdirSync(to, { recursive: true });
			for (const file of ["package.json", "package-lock.json"]) copyFileSync(join(from, file), join(to, file));
			npm(install, to);
		}
		execFileSync(process.execPath, [join(ROOT, "tools/app/compact-modules.mjs"), deps, studio, ...compress], { stdio: "inherit" });
	} finally {
		rmSync(deps, { recursive: true, force: true });
	}
	for (const name of ["dist-runtime/claude-agent-sdk/sdk.mjs", "mcp/node_modules/@modelcontextprotocol/sdk/package.json", "dist/app/index.html", "src/kernel/viewport/cc_viewport_bg.wasm.br"]) {
		const path = join(studio, name);
		if (!existsSync(path)) throw new Error(`Incomplete desktop package, missing ${path}`);
	}
	return `${files.length} package files, ${os}-${cpu} production and MCP dependencies`;
}

export function assemble(folder, { appBinary, kernelBinary, target, systemNode = false, nodeBinary = realpathSync(process.execPath) }) {
	const windows = target.includes("-windows-");
	if (!windows && !target.endsWith("-apple-darwin")) throw new Error(`Unsupported desktop target ${target}`);
	const resources = join(folder, "Resources"), runtime = join(resources, "runtime");
	const programs = windows ? folder : join(folder, "MacOS");
	const crates = dependencies(ROOT, target);
	mkdirSync(programs, { recursive: true });
	mkdirSync(runtime, { recursive: true });
	writeNotices(resources, target, crates, { systemNode });
	const node = join(runtime, windows ? "node.exe" : "node");
	const kernel = join(runtime, windows ? "cozykernel.exe" : "cozykernel");
	const app = join(programs, windows ? "CozyClay.exe" : "cozyclay-app");
	for (const [source, dest] of [[appBinary, app], [kernelBinary, kernel], [nodeBinary, node]]) {
		if ((dest === kernel && !source) || (dest === node && systemNode)) continue;
		copyFileSync(source, dest);
		if (!windows) chmodSync(dest, 0o755);
	}
	const dir = dirname(nodeBinary);
	const license = [join(dir, "LICENSE"), join(dir, "..", "LICENSE"), join(dir, "../share/doc/nodejs/LICENSE")].find(existsSync);
	if (license && !systemNode) copyFileSync(license, join(runtime, "NODE-LICENSE.txt"));
	if (windows) {
		const loader = crates.find(p => p.name === "webview2-com-sys");
		const arch = { x86_64: "x64", aarch64: "arm64", i686: "x86" }[target.split("-")[0]];
		if (!loader || !arch) throw new Error(`No WebView2 loader for ${target}`);
		copyFileSync(join(dirname(loader.manifest_path), arch, "WebView2Loader.dll"), join(programs, "WebView2Loader.dll"));
	}
	return copyStudio(join(resources, "studio"), target) + (systemNode ? ", requires Node.js >=22.19 on this system" : ", includes Node.js");
}

// Assemble and sign beside the destination before replacing a previous build. A failed
// install or signature must leave the user's working copy in place.
export function publishBundle(out, name, program, prepare) {
	mkdirSync(out, { recursive: true });
	const app = join(out, name);
	if (existsSync(app) && (!lstatSync(app).isDirectory() || !existsSync(join(app, program)))) {
		throw new Error(`Refusing to replace an unrelated folder at ${app}`);
	}
	const staging = mkdtempSync(join(out, ".cozyclay-"));
	const next = join(staging, name), previous = join(staging, "previous");
	try {
		const summary = prepare(next);
		if (!existsSync(join(next, program))) throw new Error(`Missing ${program}`);
		if (existsSync(app)) renameSync(app, previous);
		try {
			renameSync(next, app);
		} catch (error) {
			if (existsSync(previous)) renameSync(previous, app);
			throw error;
		}
		rmSync(previous, { recursive: true, force: true });
		return { app, summary };
	} finally {
		// Preserve the previous build if the OS also refused to restore it.
		if (!existsSync(previous)) rmSync(staging, { recursive: true, force: true });
	}
}
