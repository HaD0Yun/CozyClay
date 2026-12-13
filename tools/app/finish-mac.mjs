// Run the Apple-only packaging steps after the complete app layout has been assembled.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { ROOT } from "./resources.mjs";

// Installer packages often supply one universal Node binary. A single-architecture
// Studio can only start its own slice. Always work on the staged copy.
function thinNode(app, node) {
	if (!existsSync(node)) return;
	const archs = file => execFileSync("lipo", ["-archs", file], { encoding: "utf8" }).trim().split(/\s+/);
	const target = archs(app);
	if (target.length !== 1 || archs(node).length === 1) return;
	const thin = node + ".thin";
	execFileSync("lipo", [node, "-thin", target[0], "-output", thin]);
	renameSync(thin, node);
}

export function finishMac(app) {
	const contents = join(app, "Contents");
	const runtime = join(contents, "Resources", "runtime");
	thinNode(join(contents, "MacOS/cozyclay-app"), join(runtime, "node"));
	const pkg = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8"));
	// The icon, from the repository's own 512 px icon.
	const iconset = join(mkdtempSync(join(tmpdir(), "cozyclay-icon-")), "CozyClay.iconset");
	try {
		mkdirSync(iconset);
		for (const size of [16, 32, 128, 256, 512]) {
			for (const scale of [1, 2]) {
				const px = size * scale;
				if (px > 512) continue; // the source contains 512 pixels, including the Retina sizes
				const name = scale === 1 ? `icon_${size}x${size}.png` : `icon_${size}x${size}@2x.png`;
				execFileSync("sips", ["-z", String(px), String(px), join(ROOT, "public", "icons", "icon-512.png"), "--out", join(iconset, name)], { stdio: "ignore" });
			}
		}
		execFileSync("iconutil", ["-c", "icns", iconset, "-o", join(contents, "Resources", "CozyClay.icns")]);
	} finally {
		rmSync(dirname(iconset), { recursive: true, force: true });
	}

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
	for (const program of [join(runtime, "node"), join(runtime, "cozykernel")].filter(existsSync)) execFileSync("codesign", ["--force", "--sign", "-", program], { stdio: "ignore" });
	execFileSync("codesign", ["--force", "--deep", "--sign", "-", app], { stdio: "ignore" });
	execFileSync("codesign", ["--verify", "--deep", "--strict", app]);
}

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
