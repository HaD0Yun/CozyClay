// What the pose oracle's dev server wraps: every exported function of every src module is counted with its traced
// caller (the dynamic call graph the reach is read from); the pose group's own modules (callgraph-owner.mjs owner
// "pose") are also sampled.
import { owner } from "./callgraph-owner.mjs";
export const sampled = (rel) => {
	const who = owner(rel);
	return who === "pose";
};
export const traced = (rel) => (sampled(rel) ? "sample" : "count");
