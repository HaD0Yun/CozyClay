import { ko } from "../locale.js";
import { noteRedone } from "./project-telemetry.js";

// The Studio's Ctrl+Z / Ctrl+Shift+Z and Edit menu: one bus step each, with the reason when nothing moves.
export function createSceneUndo(appContext) {
	// `via`: the user's key, menu or button (edit:undone). The agent's undo_edit does not come through here.
	// A box project's undo and redo are the scene kernel's (src/kernel/scene-kernel.js): it puts the stores back.
	const kernel = () => { const bridge = appContext.sceneKernel ?? appContext.shared?.sceneKernel; return bridge && bridge.mode !== "off" ? bridge : null; };
	function kernelStep(redo) {
		const bridge = kernel();
		bridge[redo ? "redo" : "undo"]().then(answer => {
			if (answer.status === "noop") appContext.notify(redo ? ko("Nothing to redo", "다시 실행할 작업이 없어요") : ko("Nothing to undo", "실행 취소할 작업이 없어요"));
			else if (!answer.ok) appContext.notify(ko(answer.message ?? "Undo was refused", `실행 취소 불가: ${answer.message ?? ""}`));
		});
		return { ok: true, status: redo ? "applied" : "undone", via: "kernel" };
	}
	function undoScene(via) {
		// Through the bus (command-bus-telemetry.js): extracted App fixtures see only appContext here.
		const note = receipt => { try { appContext.bus.noteUndone?.(via, receipt); } catch { /* telemetry is advisory */ } };
		// An un-applied IK drag is a preview outside history: Ctrl+Z backs it out first.
		if (appContext.shared.motionDomain?.cancelPendingIkEdit?.()) {
			appContext.notify(ko("IK edit undone", "IK 수정을 되돌렸어요"));
			note(null);
			return { ok: true, status: 'done' };
		}
		if (kernel()) return kernelStep(false);
		const receipt = appContext.bus.run('edit.undo');
		note(receipt);
		// A refusal says why: the last edit belongs to a running task (parallel tasks), which its own card undoes.
		if (receipt.status === 'noop' || receipt.ok === false) appContext.notify(receipt.ok === false ? ko(receipt.message ?? "Undo was refused", `실행 취소 불가: ${receipt.message ?? ""}`) : ko("Nothing to undo", "실행 취소할 작업이 없어요"));
		return receipt;
	}
	function redoScene() {
		if (kernel()) return kernelStep(true);
		const receipt = appContext.bus.run('edit.redo');
		noteRedone(receipt); // edit:redone (project-telemetry.js): the result only
		if (receipt.status === 'noop') appContext.notify(ko("Nothing to redo", "다시 실행할 작업이 없어요"));
		return receipt;
	}
	return { undoScene, redoScene };
}
