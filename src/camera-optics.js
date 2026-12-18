// Shot optics shared by the live camera, offscreen export and review slate.
// Shift is a crop offset, not a camera rotation; verticals stay parallel.

export function repairOptics(value) {
	if (!value || typeof value !== "object" || Array.isArray(value)) return null;
	const shiftX = Number.isFinite(value.shiftX) ? Math.max(-0.5, Math.min(0.5, value.shiftX)) : 0;
	const shiftY = Number.isFinite(value.shiftY) ? Math.max(-0.5, Math.min(0.5, value.shiftY)) : 0;
	const focusTargetId = typeof value.focusTargetId === "string" && value.focusTargetId.trim() ? value.focusTargetId.trim() : null;
	const optics = {
		shiftX,
		shiftY,
		focusTargetId,
	};
	return shiftX || shiftY || focusTargetId ? optics : null;
}

export function focusDistance(cameraPosition, target) {
	if (!cameraPosition || !target) return null;
	const distance = Math.hypot(cameraPosition.x - target.x, cameraPosition.y - target.y, cameraPosition.z - target.z);
	return Number.isFinite(distance) ? distance : null;
}
