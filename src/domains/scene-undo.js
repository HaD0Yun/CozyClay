import { ko } from "../locale.js";
import { noteRedone } from "./project-telemetry.js";

// The Studio's Ctrl+Z / Ctrl+Shift+Z and Edit menu: one bus step each, with the reason when nothing moves.
export function createSceneUndo(appContext) {
	// `via`: the user's key, menu or button (edit:undone). The agent's undo_edit does not come through here.
	function undoScene(via) {
		// Through the bus (command-bus-telemetry.js): extracted App fixtures see only appContext here.
		const note = receipt => { try { appContext.bus.noteUndone?.(via, receipt); } catch { /* telemetry is advisory */ } };
		// An un-applied IK drag is a preview outside history: Ctrl+Z backs it out first.
		if (appContext.shared.motionDomain?.cancelPendingIkEdit?.()) {
			appContext.notify(ko("IK edit undone", "IK 수정을 되돌렸어요"));
			note(null);
			return { ok: true, status: 'done' };
		}
		// A box project's undo is the scene kernel's (src/kernel/scene-kernel.js): it puts the stores back.
		const kernel = appContext.sceneKernel;
		if (kernel && kernel.mode !== "off") {
			kernel.undo().then(answer => { note(answer.ok ? { ok: true, status: answer.status } : { ok: false, code: "UNDO_REFUSED", message: answer.message }); if (answer.status === "noop" || !answer.ok) appContext.notify(answer.ok ? ko("Nothing to undo", "실행 취소할 작업이 없어요") : ko(answer.message ?? "Undo was refused", `실행 취소 불가: ${answer.message ?? ""}`)); });
			return { ok: true, status: "undone", via: "kernel" };
		}
		const receipt = appContext.bus.run('edit.undo');
		note(receipt);
		// A refusal says why: the last edit belongs to a running task (parallel tasks), which its own card undoes.
		if (receipt.status === 'noop' || receipt.ok === false) appContext.notify(receipt.ok === false ? ko(receipt.message ?? "Undo was refused", `실행 취소 불가: ${receipt.message ?? ""}`) : ko("Nothing to undo", "실행 취소할 작업이 없어요"));
		return receipt;
	}
	function redoScene() {
		const kernel = appContext.sceneKernel; // a box project's redo is the scene kernel's
		if (kernel && kernel.mode !== "off") {
			kernel.redo().then(answer => { noteRedone(answer.ok ? { ok: true, status: answer.status } : { ok: false, status: "refused" }); if (answer.status === "noop" || !answer.ok) appContext.notify(answer.ok ? ko("Nothing to redo", "다시 실행할 작업이 없어요") : ko(answer.message ?? "Redo was refused", `다시 실행 불가: ${answer.message ?? ""}`)); });
			return { ok: true, status: "applied", via: "kernel" };
		}
		const receipt = appContext.bus.run('edit.redo');
		noteRedone(receipt); // edit:redone (project-telemetry.js): the result only
		if (receipt.status === 'noop') appContext.notify(ko("Nothing to redo", "다시 실행할 작업이 없어요"));
		return receipt;
	}
	return { undoScene, redoScene };
}
