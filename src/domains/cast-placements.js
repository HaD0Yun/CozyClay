import { placementRedirect } from "../kernel/cast-kernel.js";

/**
 * Pose-mode placement keys in the cast owner: the motion owner's "placement" track, published per character like a
 * take (render and gizmo read entry.placementKeys), and a move of a keyed character without a take turned into a
 * placement key at the playhead (the kernel's placementRedirect). onChange: the cast owner republishes its projection.
 */
export function createCastPlacements(onChange) {
	const placements = new Map();
	return {
		/** The entry with its placementKeys, when it has some. */
		withKeys: entry => { const placed = placements.get(entry.id); return placed?.length ? { ...entry, placementKeys: placed } : entry; },
		publish(characterId, rows) {
			if (JSON.stringify(placements.get(characterId) ?? []) === JSON.stringify(rows ?? [])) return;
			if (rows?.length) placements.set(characterId, rows); else placements.delete(characterId);
			onChange();
		},
		/** The patch left after a keyed character's x / z / rot became a placement key at frame (in the open action: one Undo). */
		redirect(appContext, characterId, frame, patch, hasTake) {
			const motion = appContext.storeDomain('motion');
			if (!motion) return patch;
			const moved = placementRedirect(placements.get(characterId), frame, patch, hasTake);
			if (!moved) return patch;
			appContext.recordAction('motion', () => motion.setPlacementKey(characterId, frame, moved.key), null, true);
			return moved.patch;
		},
	};
}
