import { sampleAt } from "../sample-at.js";

export function playbackProbe(probe, frame, fallback) {
	const sampled = probe.scene ? sampleAt(probe.scene, null, frame).subject : null;
	const carried = sampled && probe.carry ? probe.carry(sampled, frame) : sampled;
	return carried ?? fallback;
}
