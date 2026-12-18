// Use Cargo's encoded form for build paths containing spaces.
import { realpathSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../", import.meta.url));
export const cwd = join(root, "native/kernel");
export const targetDir = resolve(process.env.CARGO_TARGET_DIR || join(cwd, "target"));
const cargo = resolve(process.env.CARGO_HOME || join(homedir(), ".cargo"));
export const paths = [
	[homedir(), "/home-builder"],
	[realpathSync(root), "/cozyclay"],
	[targetDir, "/target"],
	[cargo, "/cargo"],
	[join(cargo, "registry", "src"), "/vendor"],
];
const flags = paths.map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
export const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
