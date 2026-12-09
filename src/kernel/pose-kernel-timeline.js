// The Full-Body lane's key presses on the kernel (native/kernel/PORT-pose.md, md-timeline): motion/timeline.jsx's
// + key and a key's right-click delete reach useMotion (domains/motion.js ikAddKeyframe, ikDeleteKeyframe), which
// hands them here. Each is one press in the kernel's `pose` drag form (cc-pose bind/md_timeline.rs), run as one
// transaction of the page's kernel session by pose-kernel.js `run`, which shows the changed IK keys in the page's
// motion store as one undoable page edit and tells what the kernel told ("Full-body IK key at frame N").

/**
 * The two presses as controls of `appContext.poseKernel`. `run(params)` is pose-kernel.js's one `pose` request;
 * `at()` the active character and the playhead Pose mode (or the page) holds.
 */
export function timelineKeys({ run, at }) {
	const press = after => {
		const { active, frame } = at();
		return run({ drag: { solves: [], after: [after] }, active, frame });
	};
	return {
		/** The + key (Pose mode): the tracked parts as the rig shows them at the playhead, keyed; nothing tracked: no key. */
		addKey: () => press({ addKey: true }),
		/** A key's delete (any mode): the active character's key at `keyFrame` removed; nothing without a key there. */
		deleteKey: keyFrame => press({ deleteKey: keyFrame }),
	};
}
