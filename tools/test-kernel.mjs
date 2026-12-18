import { execFileSync } from "node:child_process";
import { kernelBinary } from "../bin/agent/kernel-process.mjs";

// Motion compilation and rendering use the native kernel. Build it once,
// only for shards that need it. Hosted Linux workers have no physical GPU.
export function prepareKernel(selected) {
	if (!selected.some(file => file.startsWith("test/lowvis/") || file === "test/kernel/verify-kernel-follower.mjs")) return;
	if (kernelBinary()) return;
	if (process.env.COZYCLAY_KERNEL_BIN) throw new Error("COZYCLAY_KERNEL_BIN does not point to a file");
	const args = ["build", "--release", "--locked", "--manifest-path", "native/kernel/Cargo.toml", "-p", "cc-cli"];
	if (process.env.COZYCLAY_TEST_SOFTWARE_ADAPTER === "1") args.push("--features", "test-software-adapter");
	execFileSync("cargo", args, { stdio: "inherit" });
}
