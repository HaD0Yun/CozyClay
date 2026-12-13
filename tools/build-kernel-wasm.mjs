// Build the shared Studio module from the locked workspace. Keep local paths out of panic strings.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { cwd, env, paths, root, targetDir } from "./kernel-build-env.mjs";

const target = "wasm32-unknown-unknown";
const built = join(targetDir, target, "release");
const out = join(built, "bindings");
const bindgen = process.env.WASM_BINDGEN || "wasm-bindgen";
const pin = readFileSync(join(cwd, "Cargo.lock"), "utf8").match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)[1];
const version = execFileSync(bindgen, ["--version"], { encoding: "utf8" }).trim();
if (version !== `wasm-bindgen ${pin}`) throw new Error(`Found ${version}. Install wasm-bindgen-cli ${pin} with cargo install --locked wasm-bindgen-cli --version =${pin}`);

execFileSync("cargo", ["build", "--locked", "--release", "--lib", "--target", target, "--target-dir", targetDir, "-p", "cc-viewport"], { cwd, env, stdio: "inherit" });
execFileSync(bindgen, ["--target", "web", "--no-typescript", "--remove-name-section", "--remove-producers-section",
	"--out-dir", out, join(built, "cc_viewport.wasm")], { cwd, stdio: "inherit" });

const files = [
	[join(out, "cc_viewport_bg.wasm"), "viewport/cc_viewport_bg.wasm"],
	[join(out, "cc_viewport.js"), "viewport/cc_viewport.js"],
];
for (const [source, name] of files) {
	const bytes = readFileSync(source);
	if (paths.some(([path]) => bytes.includes(path)) || bytes.includes(".cargo/registry")) throw new Error(`${name} contains a local build path`);
	if (name.endsWith(".wasm")) {
		const exports = WebAssembly.Module.exports(new WebAssembly.Module(bytes)).map(item => item.name);
		for (const method of ["cc_alloc", "cc_free", "cc_handle", "call", "paint"]) {
			if (!exports.includes(method)) throw new Error(`Missing Studio export: ${method}`);
		}
	}
}
mkdirSync(join(root, "src/kernel/viewport"), { recursive: true });
for (const [source, name] of files) {
	const dest = join(root, "src/kernel", name);
	copyFileSync(source, dest);
	chmodSync(dest, 0o644);
}
