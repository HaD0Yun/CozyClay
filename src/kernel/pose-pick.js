// The motion domain's last two page operations on the kernel (native/kernel/PORT-pose.md, md-pick):
// - the pose pick over a take (domains/motion.js ikApplyPoseAsKey): in Pose mode over a loaded take, a pose picked in
//   the pose panel or the pose studio keys the whole body at the playhead. It is the motion action `ik.applyPose`,
//   run on the page's scene kernel through the pose controls (pose-kernel.js `action`: one kernel transaction shown
//   in the page's motion store, one undo step).
// - the object range pins' rebuild (useMotion's effect after the active take or the active character changed): the
//   kernel bakes the object pins again on the objects as they stand now and answers the live IK state it left
//   (`pose { rebuildPins: true }`, cc-pose bind/md_pick.rs); nothing is edited, no undo entry is made.
import { StudioProtocolError } from "../studio-agent-protocol.js";

const NOT_RUNNING = "The scene kernel is not running in this page.";
const bridgeOf = appContext => appContext.sceneKernel ?? globalThis.__cozyclayKernel?.bridge ?? null;

/**
 * The pose `pose` ({ bones, rootY }) keyed on the whole body of the active character at the playhead
 * (ik.applyPose). A refusal is thrown as the motion bus throws it (StudioProtocolError); the kernel's toast tells it.
 */
export function keyPickedPose(appContext, pose) {
	const kernel = appContext.poseKernel;
	if (!kernel?.ready()) throw new StudioProtocolError("TARGET_NOT_READY", NOT_RUNNING);
	const answer = kernel.action("ik.applyPose", { characterId: appContext.shared.activeChar.id, frame: appContext.shared.tlFrame, pose });
	const receipt = answer?.receipt;
	if (receipt && receipt.ok === false) throw new StudioProtocolError(receipt.code, receipt.message);
	return answer;
}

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
