// The object range pins' rebuild on the kernel (native/kernel/PORT-pose.md, md-pick): useMotion's effect after the
// active take or the active character changed. The kernel bakes the object pins again on the objects as they stand
// now and answers the live IK state it left (`pose { rebuildPins: true }`, cc-pose bind/md_pick.rs); nothing is
// edited, no undo entry is made.

const bridgeOf = appContext => appContext.sceneKernel ?? globalThis.__cozyclayKernel?.bridge ?? null;

/** Whether the page's scene kernel is open (it opens after the project; the rebuild waits for it). */
export const kernelOpen = appContext => Boolean(bridgeOf(appContext));

/**
 * The active character's object range pins rebuilt by the kernel: the live IK state it left, in the saved form
 * ({ keys, pins, pinResiduals, tracked, reset }), or null when the kernel is not running or refused.
 */
export function rebuildObjectPins(appContext) {
	const b = bridgeOf(appContext);
	if (!b) return null;
	const answer = b.call("pose", { rebuildPins: true, active: appContext.shared.activeChar?.id ?? null, frame: appContext.shared.tlFrame ?? 0 });
	return answer?.receipt?.ok ? answer.receipt.output?.live ?? null : null;
}
