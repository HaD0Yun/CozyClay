// The native scene kernel as a child process: `cozykernel serve` (native/kernel, crate cc-cli) answers one JSON line
// per request line, in order. A box project's agent tools (box-kernel-tools.mjs) and the headless run
// (box-headless.mjs) call it through here, so they need no browser page. No kernel logic lives here: a request goes
// out as written and the kernel's answer comes back as it is.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

/** Where the kernel binary is: COZYCLAY_KERNEL_BIN, else the release build in this tree, else null. */
export function kernelBinary(env = process.env) {
	if (env.COZYCLAY_KERNEL_BIN) return existsSync(env.COZYCLAY_KERNEL_BIN) ? env.COZYCLAY_KERNEL_BIN : null;
	const built = join(env.CARGO_TARGET_DIR || join(REPO, "native/kernel/target"), "release", process.platform === "win32" ? "cozykernel.exe" : "cozykernel");
	return existsSync(built) ? built : null;
}

/** An error the kernel answered: code, message and, where it has them, line and path (CONTRACT.md 13). */
export class KernelError extends Error {
	constructor(error) {
		super(error?.message ?? "the kernel answered an error");
		this.code = error?.code ?? "KERNEL";
		if (error?.line !== undefined) this.line = error.line;
		if (error?.path !== undefined) this.path = error.path;
	}
}

/**
 * startKernel({ binary?, root?, env? }) -> { call(method, session, params) -> result, close(), pid, alive() }
 * root: the folder under which each session opened without its own journal keeps one (`serve --root`).
 * call rejects with a KernelError when the kernel answers ok: false, and with a plain Error when the process is gone.
 */
export function startKernel({ binary = kernelBinary(), root = null, env = process.env } = {}) {
	if (!binary) throw Object.assign(new Error("the scene kernel is not built: run npm run build:kernel (or set COZYCLAY_KERNEL_BIN)"), { code: "CAPABILITY_MISSING" });
	const child = spawn(binary, ["serve", ...(root ? ["--root", root] : [])], { stdio: ["pipe", "pipe", "pipe"], env });
	const waiting = new Map();
	let next = 1, buffer = "", gone = null, stderr = "";
	const fail = error => { gone = error; for (const { reject } of waiting.values()) reject(error); waiting.clear(); };
	child.stdout.setEncoding("utf8");
	child.stdout.on("data", chunk => {
		buffer += chunk;
		for (let at = buffer.indexOf("\n"); at !== -1; at = buffer.indexOf("\n")) {
			const line = buffer.slice(0, at); buffer = buffer.slice(at + 1);
			if (!line.trim()) continue;
			let response; try { response = JSON.parse(line); } catch { continue; }
			const pending = waiting.get(response.id);
			if (!pending) continue;
			waiting.delete(response.id);
			if (response.ok) pending.resolve(response.result); else pending.reject(new KernelError(response.error));
		}
	});
	child.stderr.setEncoding("utf8");
	child.stderr.on("data", chunk => { stderr = (stderr + chunk).slice(-2000); });
	child.on("error", error => fail(Object.assign(new Error(`the scene kernel could not start: ${error.message}`), { code: "CAPABILITY_MISSING" })));
	child.on("exit", (code, signal) => fail(Object.assign(new Error(`the scene kernel ended (${signal ?? `exit ${code}`})${stderr ? `: ${stderr.trim().split("\n").at(-1)}` : ""}`), { code: "KERNEL_GONE" })));
	child.stdin.on("error", () => {});
	const call = (method, session, params = {}) => new Promise((resolveCall, reject) => {
		if (gone) { reject(gone); return; }
		const id = next++;
		waiting.set(id, { resolve: resolveCall, reject });
		child.stdin.write(`${JSON.stringify({ id, method, ...(session ? { session } : {}), params })}\n`);
	});
	const close = () => new Promise(done => {
		if (child.exitCode !== null || child.signalCode !== null) { done(); return; }
		child.once("exit", () => done());
		child.stdin.end();
		setTimeout(() => { try { child.kill("SIGTERM"); } catch { /* gone */ } }, 2000).unref();
	});
	return { call, close, pid: child.pid, alive: () => !gone };
}
