import { spawnSync } from "node:child_process";
import { Worker, parentPort, workerData } from "node:worker_threads";
import vm from "node:vm";

// One-shot commands and detailed syntax diagnostics. Never import the user's module.
export function checkSyntax(source) {
	const checked = spawnSync(process.execPath, ["--input-type=module", "--check"], {
		input: source, encoding: "utf8", timeout: 5000, windowsHide: true,
		// Inside an Electron host the executable is Electron, which acts as Node only when told to.
		...(process.versions.electron && { env: { ...process.env, ELECTRON_RUN_AS_NODE: "1" } }),
	});
	if (checked.error) throw checked.error;
	if (checked.status !== 0) throw new Error(checked.stderr.trim().slice(0, 1200) || "Invalid JavaScript");
}

// Only parse. Neither link nor evaluate the module, even when it has imports.
// The flag is confined to this worker, not the editor or the user's Node process.
if (workerData === "cozyclay-scene-parse") {
	parentPort.on("message", source => {
		try {
			new vm.SourceTextModule(source);
			parentPort.postMessage(true);
		} catch { parentPort.postMessage(false); }
	});
}

// The stdio transport dispatches one tool at a time. Reuse its parser across
// revisions, falling back to --check on unsupported runtimes or invalid input.
export function createParser() {
	let worker;
	function dispose() {
		worker?.terminate();
		worker = null;
	}
	async function validate(source) {
		if (!worker) {
			try {
				worker = new Worker(new URL(import.meta.url), {
					workerData: "cozyclay-scene-parse", execArgv: ["--experimental-vm-modules", "--no-warnings"],
				});
			} catch { return checkSyntax(source); }
		}
		const active = worker;
		const valid = await new Promise(resolve => {
			const timer = setTimeout(failed, 5000);
			function done(result) {
				clearTimeout(timer);
				active.off("error", failed).off("exit", failed).off("message", done);
				resolve(result);
			}
			function failed() { dispose(); done(false); }
			active.once("error", failed).once("exit", failed).once("message", done);
			active.postMessage(source);
		});
		if (!valid) checkSyntax(source);
	}
	return { validate, dispose };
}
