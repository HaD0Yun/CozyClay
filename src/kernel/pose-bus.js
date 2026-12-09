// The motion bus's pose commands on the page's scene kernel (native/kernel/PORT-pose.md, md-bus).
// commands/motion.js registers ik.applyPose, motion.rangePin.apply / remove, ik.moveKey and the IK key commands
// (ik.setKey / removeKey / clearKeys and their character.* names). They check their arguments as before; the edit
// itself is the kernel's `pose` method in its action form (cc-pose bind/session.rs `run`: the port of the motion
// domain's edit, one kernel transaction), shown in the page's motion store by pose-kernel.js as one page edit, so the
// bus's own action (one undo entry) holds it. A refusal is thrown with the kernel's code and message, as the motion
// domain threw it; nothing is told to the user (the bus answers its caller).
import { StudioProtocolError } from "../studio-agent-protocol.js";
import { activeScene } from "./kernel-doc.js";
import { refuseRigOnly } from "../character-kind.js";

const NOT_RUNNING = "The scene kernel is not running in this page.";
// The rig-only commands and the feature each names: a capsule figure is refused here first, as the motion domain did,
// so the refusal keeps the page's words for its toast (character-kind.js uiMessage); the kernel refuses it the same way.
const RIG_ONLY = { "ik.applyPose": "pose", "ik.setKey": "ik", "character.setIkKey": "ik", "motion.rangePin.apply": "ik" };

/**
 * Runs the motion bus action `id` with `args` on the page's scene kernel (`appContext.poseKernel`, pose-kernel.js).
 * Answers the handler's output where the motion domain answered one: `motion.rangePin.apply` gives `{ residuals }`
 * (the pin's residuals as the kernel saved them); every other action gives undefined.
 */
export function runPoseBus(appContext, id, args) {
	if (RIG_ONLY[id]) refuseRigOnly(appContext.storeDomain?.("cast")?.read().find(row => row.id === args.characterId), RIG_ONLY[id]);
	const kernel = appContext?.poseKernel ?? null;
	if (!kernel?.ready()) throw new StudioProtocolError("TARGET_NOT_READY", NOT_RUNNING);
	const answer = kernel.action(id, args, { quiet: true });
	const receipt = answer?.receipt;
	if (!receipt) throw new StudioProtocolError("TARGET_NOT_READY", NOT_RUNNING);
	if (receipt.ok === false) {
		// the kernel answers a refusal whose code is outside the bus's codes as the bus's own INVALID_RECEIPT
		// (command-bus.js validateReceipt); thrown with its own code, the page's bus meets the same check
		const outside = receipt.code === "INVALID_RECEIPT" && /^\$\.code: "([^"]+)" is not one of/.exec(receipt.message ?? "");
		throw new StudioProtocolError(outside ? outside[1] : receipt.code, receipt.message ?? "");
	}
	if (id !== "motion.rangePin.apply") return undefined;
	const bridge = appContext.sceneKernel ?? globalThis.__cozyclayKernel?.bridge ?? null;
	const row = (activeScene(bridge?.document())?.stage?.characters ?? []).find(entry => entry.id === args.characterId);
	const saved = (row?.ikEdits?.pinResiduals ?? []).find(entry => Array.isArray(entry) && entry[0] === args.pin?.id);
	return { residuals: (saved?.[1] ?? []).map(entry => ({ ...entry })) };
}
