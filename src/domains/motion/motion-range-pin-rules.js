// The range pin panel's checks (conflict frames, overlap, the overlap message) run on the kernel since the panel moved
// there (src/kernel/pose-kernel.js; cc-pose m/domains_motion_motion_range_pin_rules.rs). What the page keeps:
export function ensureRangePinState(state) {
	if (!state) return state;
	if (!(state.pins instanceof Map)) state.pins = new Map();
	if (!(state.pinResiduals instanceof Map)) state.pinResiduals = new Map();
	return state;
}
const sameValues = (a, b) => a === b || (Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((value, i) => Object.is(value, b[i])));
/** Two Pin previews show the same thing: the Pin panel re-previews after every frame commit, and an unchanged one must not re-render App (#1195). */
export function sameRangePinPreview(a, b) {
	return Boolean(a && b) && a.draft === b.draft && a.track === b.track && a.overlapError === b.overlapError && sameValues(a.target, b.target) && sameValues(a.conflictFrames, b.conflictFrames);
}
