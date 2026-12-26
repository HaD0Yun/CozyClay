// A local, installable scene editor. The package has no runtime dependencies
// and does not ship the application launcher, an agent SDK, models or the CLI
// for the legacy live hub. npm run pack:scene first rebuilds the static files.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const out = join(root, "artifacts", "scene");
mkdirSync(out, { recursive: true });
const stage = mkdtempSync(join(out, "pack-"));
const { version, license, engines, repository } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
try {
	for (const part of ["bin/scene", "bin/host-secret.mjs", "dist/scene-node", "LICENSE", "LICENSES", "LICENSING.md", "THIRD_PARTY_NOTICES.md"]) {
		cpSync(join(root, part), join(stage, part), { recursive: true });
	}
	cpSync(join(root, "scene/README.md"), join(stage, "README.md"));
	writeFileSync(join(stage, "package.json"), JSON.stringify({
		name: "cozyclay-scene", version, private: true, license, repository, engines, type: "module",
		bin: { "cclay-scene": "bin/scene/cli.mjs" },
	}, null, 2) + "\n");
	// npm sets npm_execpath to the JS entry point on both Windows and macOS.
	const output = execFileSync(process.execPath, [process.env.npm_execpath, "pack", "--ignore-scripts", "--json", "--pack-destination", out],
		{ cwd: stage, encoding: "utf8" });
	const [packed] = JSON.parse(output);
	console.log(join(out, packed.filename), packed.size, "bytes");
} finally { rmSync(stage, { recursive: true, force: true }); }
