// Built-in and imported skeletons used for posing and playback.
import xBot from "./x-bot-tpose.json" with { type: "json" };
import yBot from "./y-bot-tpose.json" with { type: "json" };
import { createSkeleton } from "../compiler/skeleton.js";

const RIGS = { "x-bot-tpose": xBot, "y-bot-tpose": yBot }, SHIPPED = new Set(Object.keys(RIGS));
const cache = new Map();

/** Skeleton for a character model id, or null for an unknown rig. */
export function skeletonFor(model) {
	if (!RIGS[model]) return null;
	if (!cache.has(model)) cache.set(model, createSkeleton(RIGS[model]));
	return cache.get(model);
}

/** Register a project rig and invalidate its cached skeleton. Built-in ids are reserved. */
export function registerRig(id, rig) {
	if (typeof id !== "string" || !id) throw new Error("registerRig: id must be a non-empty string");
	if (SHIPPED.has(id)) throw new Error(`registerRig: "${id}" is a shipped rig (${[...SHIPPED].join(", ")}); register the adapted rig under an id of its own`);
	if (!Array.isArray(rig?.bones) || !rig.landmarks) throw new Error(`registerRig: rig "${id}" needs bones and landmarks (x-bot-tpose.json's shape)`);
	const entry = { ...rig, model: id }, sk = createSkeleton(entry);
	RIGS[id] = entry;
	cache.set(id, sk);
}
