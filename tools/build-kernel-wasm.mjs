// Build both Studio modules from the same locked workspace. Keep local paths out of panic strings.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, readFileSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const cwd = join(root, "native/kernel");
const target = "wasm32-unknown-unknown";
const targetDir = resolve(process.env.CARGO_TARGET_DIR || join(cwd, "target"));
const built = join(targetDir, target, "release");
const out = join(built, "bindings");
const bindgen = process.env.WASM_BINDGEN || "wasm-bindgen";
const pin = readFileSync(join(cwd, "Cargo.lock"), "utf8").match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)[1];
const version = execFileSync(bindgen, ["--version"], { encoding: "utf8" }).trim();
if (version !== `wasm-bindgen ${pin}`) throw new Error(`Found ${version}. Install wasm-bindgen-cli ${pin} with cargo install --locked wasm-bindgen-cli --version =${pin}`);

const cargo = resolve(process.env.CARGO_HOME || join(homedir(), ".cargo"));
const paths = [
	[homedir(), "/home-builder"],
	[realpathSync(root), "/cozyclay"],
	[targetDir, "/target"],
	[cargo, "/cargo"],
	[join(cargo, "registry", "src"), "/vendor"],
];
// Cargo's encoded form preserves spaces in the checkout and registry paths.
const flags = paths.map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
execFileSync("cargo", ["build", "--locked", "--release", "--lib", "--target", target, "--target-dir", targetDir, "-p", "cc-wasm", "-p", "cc-viewport"], { cwd, env, stdio: "inherit" });
execFileSync(bindgen, ["--target", "web", "--no-typescript", "--out-dir", out, join(built, "cc_viewport.wasm")], { cwd, stdio: "inherit" });

const files = [
	[join(built, "cc_wasm.wasm"), "cc-kernel.wasm"],
	[join(out, "cc_viewport_bg.wasm"), "viewport/cc_viewport_bg.wasm"],
	[join(out, "cc_viewport.js"), "viewport/cc_viewport.js"],
];
for (const [source, name] of files) {
	const bytes = readFileSync(source);
	if (paths.some(([path]) => bytes.includes(path)) || bytes.includes(".cargo/registry")) throw new Error(`${name} contains a local build path`);
	if (name.endsWith(".wasm") && !WebAssembly.validate(bytes)) throw new Error(`Invalid module: ${name}`);
}
mkdirSync(join(root, "src/kernel/viewport"), { recursive: true });
for (const [source, name] of files) {
	const dest = join(root, "src/kernel", name);
	copyFileSync(source, dest);
	chmodSync(dest, 0o644);
}
