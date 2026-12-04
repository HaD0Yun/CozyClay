import { isProxyFigure } from "./scenes.js";
import { samplePlacement } from "./motion/placement-keys.js";

// Frame-addressed scene placement. No renderer or waypoint authoring state.
export function sampleRootPath(character, frame, { fps = 24 } = {}) {
	const waypoints = character.layer?.waypoints ?? [];
	if (!waypoints.length) return null;
	const base = { x: character.x, z: character.z, heading: character.rot };
	if (frame <= 0) return base;
	let previous = { frame: 0, ...base };
	let sampled = base;
	for (const pin of waypoints) {
		const dx = pin.x - previous.x;
		const dz = pin.z - previous.z;
		// It faces the way it travels; a pin's own heading (box previs: turning to sit on a seat) takes over at its frame.
		const travel = dx || dz ? Math.atan2(dx, dz) * 180 / Math.PI : sampled.heading;
		const heading = Number.isFinite(pin.heading) && (frame >= pin.frame || !(dx || dz)) ? pin.heading : travel;
		const weight = Math.min(1, (frame / fps - previous.frame / fps) / (pin.frame / fps - previous.frame / fps));
		sampled = {
			x: previous.x + dx * weight,
			z: previous.z + dz * weight,
			heading,
			// A pin's posture (box previs: stand, sit, lie) holds from its frame on; before it, the one before holds.
			...(frame >= pin.frame && pin.posture ? { posture: pin.posture } : sampled.posture ? { posture: sampled.posture } : {}),
			// a capsule figure's height (box previs) steps with its pins the same way
			...(frame >= pin.frame && Number.isFinite(pin.y) ? { y: pin.y } : Number.isFinite(sampled.y) ? { y: sampled.y } : {}),
		};
		if (frame <= pin.frame) return sampled;
		previous = pin;
	}
	return sampled;
}

// takeRoot is an already sampled world-space { x, z, rot? } supplied by the
// take owner.
export function resolveCharacterPlacement(character, frame, { takeRoot = null } = {}) {
	const base = { x: character.x, ...(Number.isFinite(character.y) ? { y: character.y } : {}), z: character.z, rot: character.rot, posture: character.posture, pose: character.pose };
	if (takeRoot) return { ...base, ...takeRoot };
	const root = sampleRootPath(character, frame);
	if (root) return { ...base, x: root.x, z: root.z, rot: root.heading, ...(root.posture ? { posture: root.posture } : {}), ...(Number.isFinite(root.y) ? { y: root.y } : {}) };
	return base;
}

// Rendering and export share the same placement policy. A rigged character's
// authored waypoints belong to its take, not its world transform; only proxy
// figures use the root-path sampler without a take.
export function placementAt(character, frame, { takeRoot = null } = {}) {
	if (takeRoot) return resolveCharacterPlacement(character, frame, { takeRoot });
	// Pose-mode placement keys (motion/placement-keys.js) move a character without a take between its keyed spots.
	const keyed = samplePlacement(character.placementKeys, frame);
	if (keyed) return { ...character, ...keyed };
	if (isProxyFigure(character)) return resolveCharacterPlacement(character, frame);
	return character;
}
