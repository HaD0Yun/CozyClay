// Cache the skeleton until a project supplies different rig data for the same model.
import { registerRig, skeletonFor } from "./index.js";

/** The bodies motion3 ships (rigs/index.js): a character on one carries no rig, and the MotionBricks fill runs on these only. */
const BUILT_IN = new Set(["x-bot-tpose", "y-bot-tpose"]);
const posted = new Map();


/**
 * ensureRig(model, rig) -> skeletonFor(model): registers rig JSON `rig` as character model `model` unless this same JSON
 * is registered as it already. A built-in model refuses a rig (INVALID_ARGUMENT); registerRig's own checks throw too.
 */
export function ensureRig(model, rig) {
	if (BUILT_IN.has(model)) throw Object.assign(new Error(`${model} is a built-in rig: its character carries no rig`), { code: "INVALID_ARGUMENT" });
	const key = JSON.stringify(rig);
	if (posted.get(model) !== key) {
		posted.delete(model);
		registerRig(model, rig);
		posted.set(model, key);
	}
	return skeletonFor(model);
}

/** Whether a body `size` times its rig's own is the rig's own body: a compile for it runs on the rig as shipped. */
export const ownSize = size => !(size > 0) || Math.abs(size - 1) <= 1e-6;
