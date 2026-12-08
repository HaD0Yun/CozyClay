// Who ports a src module, for the pose group's call graph and traces (callgraph.mjs, modules.mjs).
export const ENTRIES = [
	"posestudio.jsx", "pose-overlays.jsx", "finger-handles.jsx", "pose-gizmo.js", "pose-key-ghosts.jsx", "fix-original-ghost.jsx",
	"pose-entry.js", "pose-fade.js", "ik-camera.js", "poses.js", "pose-thumbs.js", "range-pin-object-transform.js",
	"domains/motion.js", "commands/motion.js", "commands/motion-timing.js",
	"poser/ui/rig-bridge.js",
];
const POSE = new Set([
	...ENTRIES,
	"domains/motion/fix-islands.js", "domains/motion/motion-intent-codec.js", "domains/motion/motion-range-pin-rules.js",
	"domains/motion/pose-keys.js", "domains/motion/take-source.js",
]);
/** Who ports a module: this group (pose), motion3 (this group, by reach), Auto Pose's model side, or another group. */
export function owner(rel) {
	if (POSE.has(rel)) return "pose";
	if (rel.startsWith("motion3/")) return "motion3";
	if (/^motion\/(ik|range-pin|fingers|fingertip-pick|find-bone|fix-|far-box|collision-blockers|contact-project|center-of-mass|ground|placement-keys|pose-|rig-snapshot|physics-(review|support|surface))/.test(rel)) return "pose";
	if (rel.startsWith("motion-v4/")) return "motion-v4";
	if (/^poser\/ui\//.test(rel)) return "auto-pose-ui";
	if (/^poser\//.test(rel)) return "auto-pose";
	if (/^(panels|shell)\//.test(rel) || /\.jsx$/.test(rel)) return "panel-or-screen";
	return "other";
}
