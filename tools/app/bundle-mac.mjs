#!/usr/bin/env node
// Makes dist-app/CozyClay.app: the app (native/app) with everything it starts inside, so that it runs on a Mac with
// no Node and no Rust installed.
//
//   CozyClay.app/Contents/MacOS/cozyclay-app        the window (native/app, cargo build --release)
//   CozyClay.app/Contents/Resources/studio/         what the npm package ships (npm pack's own file list, with the
//                                                   built dist) and the production node_modules
//   CozyClay.app/Contents/Resources/runtime/node    the Node program running this script, which runs the launcher
//   CozyClay.app/Contents/Resources/runtime/cozykernel  the scene kernel (native/kernel, crate cc-cli)
//   CozyClay.app/Contents/Resources/CozyClay.icns   from public/icons/icon-512.png
//
// usage: node tools/app/bundle-mac.mjs [--app <cozyclay-app binary>] [--kernel <cozykernel binary>] [--out <folder>]
// The page must be built first (npm run build). Without --app and --kernel the binaries are taken from
// $CARGO_TARGET_DIR/release, else from each package's own target/release. The bundle is signed ad hoc (codesign -s -),
// which lets it start on the Mac that made it; another Mac's Gatekeeper asks before the first start.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const arg = (name) => { const i = process.argv.indexOf(name); return i > 1 ? process.argv[i + 1] : null; };
const fail = (message) => { console.error(`bundle-mac: ${message}`); process.exit(1); };
if (process.platform !== "darwin") fail("makes a macOS bundle and needs macOS tools (codesign, sips, iconutil)");

const targetDir = (pkg) => process.env.CARGO_TARGET_DIR || join(ROOT, pkg, "target");
const appBinary = resolve(arg("--app") ?? join(targetDir("native/app"), "release", "cozyclay-app"));
const kernelBinary = resolve(arg("--kernel") ?? process.env.COZYCLAY_KERNEL_BIN ?? join(targetDir("native/kernel"), "release", "cozykernel"));
const out = resolve(arg("--out") ?? join(ROOT, "dist-app"));
if (!existsSync(appBinary)) fail(`no app binary at ${appBinary}: cargo build --release --manifest-path native/app/Cargo.toml`);
if (!existsSync(kernelBinary)) fail(`no kernel binary at ${kernelBinary}: npm run build:kernel`);
if (!existsSync(join(ROOT, "dist", "app", "index.html"))) fail("the page is not built: npm run build");

const pkg = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8"));
const app = join(out, "CozyClay.app");
const contents = join(app, "Contents");
const studio = join(contents, "Resources", "studio");
const runtime = join(contents, "Resources", "runtime");
rmSync(app, { recursive: true, force: true });
for (const dir of [join(contents, "MacOS"), studio, runtime]) mkdirSync(dir, { recursive: true });

// What the npm package ships, by npm's own reading of "files" (no package scripts run).
const packed = JSON.parse(execFileSync("npm", ["pack", "--dry-run", "--json", "--ignore-scripts"], { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 64 * 1024 * 1024 }))[0];
for (const { path } of packed.files) {
	mkdirSync(dirname(join(studio, path)), { recursive: true });
	copyFileSync(join(ROOT, path), join(studio, path));
}
// The production dependencies as installed here (npm ls --omit=dev), each package folder once.
const listed = execFileSync("npm", ["ls", "--omit=dev", "--all", "--parseable"], { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 64 * 1024 * 1024 })
	.split("\n").map((line) => line.trim()).filter((line) => line && line !== ROOT && line.startsWith(join(ROOT, "node_modules") + sep)).sort();
let copiedDependencies = 0;
for (let i = 0, last = null; i < listed.length; i += 1) {
	const path = listed[i];
	if (last && path.startsWith(last + sep)) continue; // inside a package folder already copied
	cpSync(path, join(studio, relative(ROOT, path)), { recursive: true, dereference: true });
	last = path;
	copiedDependencies += 1;
}

// The programs the app starts.
copyFileSync(realpathSync(process.execPath), join(runtime, "node"));
copyFileSync(kernelBinary, join(runtime, "cozykernel"));
copyFileSync(appBinary, join(contents, "MacOS", "cozyclay-app"));
for (const program of [join(runtime, "node"), join(runtime, "cozykernel"), join(contents, "MacOS", "cozyclay-app")]) chmodSync(program, 0o755);

// The icon, from the repository's own 512 px icon.
const iconset = join(mkdtempSync(join(tmpdir(), "cozyclay-icon-")), "CozyClay.iconset");
mkdirSync(iconset);
for (const size of [16, 32, 128, 256, 512]) {
	for (const scale of [1, 2]) {
		const px = Math.min(size * scale, 512);
		const name = scale === 1 ? `icon_${size}x${size}.png` : `icon_${size}x${size}@2x.png`;
		execFileSync("sips", ["-z", String(px), String(px), join(ROOT, "public", "icons", "icon-512.png"), "--out", join(iconset, name)], { stdio: "ignore" });
	}
}
execFileSync("iconutil", ["-c", "icns", iconset, "-o", join(contents, "Resources", "CozyClay.icns")]);
rmSync(dirname(iconset), { recursive: true, force: true });

const plist = {
	CFBundleName: "CozyClay",
	CFBundleDisplayName: "CozyClay",
	CFBundleIdentifier: "org.cozyclay.app",
	CFBundleExecutable: "cozyclay-app",
	CFBundleIconFile: "CozyClay",
	CFBundlePackageType: "APPL",
	CFBundleShortVersionString: pkg.version,
	CFBundleVersion: pkg.version,
	CFBundleInfoDictionaryVersion: "6.0",
	LSMinimumSystemVersion: "13.0",
	LSApplicationCategoryType: "public.app-category.graphics-design",
	NSHighResolutionCapable: true,
	NSSupportsAutomaticGraphicsSwitching: true,
	// The page talks to the launcher on 127.0.0.1 over plain HTTP.
	NSAppTransportSecurity: { NSAllowsLocalNetworking: true },
};
writeFileSync(join(contents, "Info.plist"), plistXml(plist));
writeFileSync(join(contents, "PkgInfo"), "APPL????");

// Ad hoc signature over the whole bundle (the programs inside first), so that it starts.
for (const program of [join(runtime, "node"), join(runtime, "cozykernel")]) execFileSync("codesign", ["--force", "--sign", "-", program], { stdio: "ignore" });
execFileSync("codesign", ["--force", "--deep", "--sign", "-", app], { stdio: "ignore" });
execFileSync("codesign", ["--verify", "--deep", "--strict", app]);

const kb = Number(execFileSync("du", ["-sk", app], { encoding: "utf8" }).split(/\s/)[0]);
console.log(`bundle-mac: ${app}: ${(kb / 1024).toFixed(0)} MB (${packed.files.length} package files, ${copiedDependencies} dependency folders, node ${process.version}, signed ad hoc)`);

function plistXml(dict) {
	const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
	const value = (v, pad) => {
		if (v === true) return `${pad}<true/>`;
		if (v === false) return `${pad}<false/>`;
		if (typeof v === "object") return `${pad}<dict>\n${Object.entries(v).map(([k, x]) => `${pad}\t<key>${esc(k)}</key>\n${value(x, `${pad}\t`)}`).join("\n")}\n${pad}</dict>`;
		return `${pad}<string>${esc(v)}</string>`;
	};
	return `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0">\n${value(dict, "")}\n</plist>\n`;
}

