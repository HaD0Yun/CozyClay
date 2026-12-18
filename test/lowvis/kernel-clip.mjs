// Test fixtures on the kernel (cc-kernel told.rs): the clips, texts and motion tool the tests used to take from the JS
// engine, now the kernel's.
//   clipOf(spec, scene)   the engine's clip of a spec in a scene (spec.demo its name, "x" when it has none), as the motion
//                         tool writes it (parsed JSON, arrays rounded to 1e-5); throws the engine's words (kernel module)
//   told(method, params)  one told.* read of the kernel module (told.prompt, told.manualParts, ...)
//   kernelTool()          the kernel's motion tool (compile.*, the cozykernel process): what runScene takes as compileTool;
//                         one process for the test file, started on first use; closeKernel() ends it
import { kernelResult, loadKernelWasm } from "../../src/kernel/kernel-wasm.js";
import { startKernel } from "../../bin/agent/kernel-process.mjs";
import { kernelCompileTool } from "../../bin/agent/human-kernel-motion.mjs";

const kernel = await loadKernelWasm();

export const told = (method, params = {}) => kernelResult(kernel.call({ method, params: JSON.parse(JSON.stringify(params)) }));
export const clipOf = (spec, scene) => told("told.clip", { spec, scene }).clip;

let running = null;
export const kernelTool = () => kernelCompileTool(running ??= startKernel());
export const closeKernel = async () => { await running?.close(); running = null; };
