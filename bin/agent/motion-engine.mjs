// The motion engine's switches for the Studio agent, read from the environment.
//   COZYCLAY_MOTION_DIRECT=on       the motion request goes straight to the motion writer
//   COZYCLAY_MOTION_OFF=pace,turn   engine steps of the lowvis engine switched off by name (the kernel's `told.off`);
//                                   body off: a character has no scale or tint in a motion, and one at another scale than 1 is not animated
//   COZYCLAY_MOTION_MODEL=<id>      the motion writer's model (default claude-opus-5-5); COZYCLAY_MOTION_EFFORT its effort (default medium)

// The motion engine is the kernel's (native/kernel crate cc-told, the port of the lowvis engine and its motion tool): the
// writer's tool runs in the kernel process (writerKernel), the plain reads in the kernel module (toldRead).
import { kernelBinary, startKernel } from "./kernel-process.mjs";
import { kernelResult, loadKernelWasm } from "../../src/kernel/kernel-wasm.js";

/** One plain read of the motion tool's code in the kernel module, loaded on first use (cc-kernel told.rs `told.*`). */
export async function toldRead(method, params = {}) {
	return kernelResult((await loadKernelWasm()).call({ method, params }));
}

let writing = null;
/**
 * The kernel process the motion writer's tool runs in (`compile.*`: it writes the run's clip and sheets): one per
 * sidecar, started on first use; one that ended is started again. It opens no session. Throws (code CAPABILITY_MISSING)
 * when the kernel is not built.
 */
export function writerKernel(env = process.env) {
	if (!writing?.alive()) writing = startKernel({ binary: kernelBinary(env), env });
	return writing;
}

/**
 * The motion writer's model and effort: claude-opus-5-5 at medium unless COZYCLAY_MOTION_MODEL / COZYCLAY_MOTION_EFFORT
 * name others. The engine and the manual stay as they are, so the same requests can be run on another model.
 */
export const motionWriter = (env = process.env) => ({ model: env?.COZYCLAY_MOTION_MODEL || "claude-opus-5-5", effort: env?.COZYCLAY_MOTION_EFFORT || "medium" });

/** Whether COZYCLAY_MOTION_DIRECT is "on". */
export const motionDirect = (env = process.env) => env?.COZYCLAY_MOTION_DIRECT === "on";

/** The engine steps listed in COZYCLAY_MOTION_OFF (comma separated, of the kernel's `told.off` names). Rejects any other name. */
export async function motionOff(env = process.env) {
	const list = String(env?.COZYCLAY_MOTION_OFF ?? "").split(",").map(s => s.trim()).filter(Boolean);
	if (!list.length) return [];
	const STEPS = (await toldRead("told.off")).off, bad = list.filter(s => !STEPS.includes(s));
	if (bad.length) throw new Error(`COZYCLAY_MOTION_OFF: want any of ${STEPS.join(", ")}, got ${bad.join(", ")}`);
	return [...new Set(list)];
}

/**
 * The editor actions the Studio agent does not see (agent-view.mjs): the old motion engine's actions and the hand-fix
 * actions of a rig body. Body motion is the motion tool's work (motion-door.mjs). The editor and MCP keep them.
 */
export const HIDDEN_ACTIONS = Object.freeze([
	"motion.compile", "motion.describe", "motion.report", "motion.keyObject", "motion.fill", "motion.primitive", "motion.qa",
	"character.setIkKey", "character.removeIkKey", "character.clearIkKeys", "objects.batch", "character.setPose", "ik.applyPose",
	"motion.rangePin.apply", "motion.rangePin.remove", "ik.setKey", "ik.removeKey", "ik.clearKeys", "ik.moveKey",
]);
