// The scene language and its store, without the window, GPU or motion writer.
import { execFileSync } from "node:child_process";
import { cwd, env, targetDir } from "./kernel-build-env.mjs";

const args = process.argv.slice(2);
const wasm = args[0] === "--wasm";
const crate = wasm ? ["cc-wasm", "--lib", "--target", "wasm32-unknown-unknown"] : ["cc-cli", "--bin", "cozykernel"];
execFileSync("cargo", ["build", "--locked", "--profile", "compact", "--no-default-features",
	"--target-dir", targetDir, "-p", ...crate, ...args.slice(wasm ? 1 : 0)], { cwd, env, stdio: "inherit" });
