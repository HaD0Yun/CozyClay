import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { ko } from "../locale.js";
import { useStudioShell } from "../shell/studio-shell-context.js";
import { agentTurnRunning, subscribeAgentTurns } from "../workflow/agent-turn-telemetry.js";
import { createUpdatePoller, reloadAfterRestart, updateBlocked } from "./update-client.js";
import { noteNoticeShown, noteUpdateClicked, noteUpdatePolled, noteUpdateRestarted } from "./update-telemetry.js";
import UpdateDialog, { copyText } from "./UpdateDialog.jsx";
import { hintText } from "./update-hint.js";
import "./update.css";

// The update notice (U1): a top-bar chip, never a toast and never a dialog
// that opens by itself. It renders nothing on a hosted page (the poller is a
// no-op without window.__COZYCLAY_RUNTIME__) and nothing until a poll says so.
// #1438: 72 people saw the grey "Update X" label in 14 days and 4 clicked it, so
// the available view is an accent pill with the release's one line and its own
// action button (Update now, or Copy the npx command); the chip still opens the
// dialog for details. A launch with no command to copy (#1413: an installer,
// desktop or store start, or an unknown install) gets no pill action; the dialog
// says what to do. Update now from the pill restarts by itself when the
// install lands, unless a turn, an export or a recording is running by then.
function inlineLabel(state, copied) {
	if (state.actions.includes("update_now")) return ko("Update now", "지금 업데이트", "立即更新");
	if (copied) return ko("Copied", "복사했어요", "已复制");
	if (state.install === "npx") return ko(`Copy ${state.command}`, `${state.command} 복사`, `复制 ${state.command}`);
	return ko("Copy command", "명령 복사", "复制命令");
}

function inlineTitle(state) {
	if (state.actions.includes("update_now")) return ko("Installs the new version, then restarts CozyClay. Your project stays open.", "새 버전을 설치하고 CozyClay를 다시 시작해요. 프로젝트는 열린 채로 있어요.", "安装新版本后重启 CozyClay。项目保持打开。");
	if (state.install === "npx") return ko(`Quit CozyClay in the terminal (Ctrl+C), then run ${state.command} to start the new version.`, `터미널에서 CozyClay를 종료(Ctrl+C)하고 ${state.command}를 실행하면 새 버전이 시작돼요.`, `在终端中退出 CozyClay（Ctrl+C），然后运行 ${state.command} 即可启动新版本。`);
	// A project install (#1413) runs its command in that project's folder.
	if (state.install === "local") return hintText(state);
	return ko(`Run ${state.command} in a terminal.`, `터미널에서 ${state.command}를 실행하세요.`, `请在终端中运行 ${state.command}。`);
}
function chipLabel(state) {
	const v = state.latest;
	switch (state.view) {
		case "updating": return ko("Updating…", "업데이트 중…", "正在更新…");
		case "restart_needed": return ko("Restart to finish", "다시 시작하면 끝나요", "重启以完成");
		case "restarting": return ko("Restarting…", "다시 시작하는 중…", "正在重启…");
		case "restarted": return ko(`Updated to ${v}`, `${v}로 업데이트됨`, `已更新到 ${v}`);
		case "restart_timeout": return ko("Restart didn't finish", "다시 시작하지 못했어요", "重启未完成");
		case "restart_refused": return ko("Restart didn't start", "다시 시작을 못 했어요", "无法重启");
		case "failed": return ko("Update failed", "업데이트 실패", "更新失败");
		default: return ko(`Update ${v}`, `${v} 업데이트`, `更新到 ${v}`);
	}
}

export default function UpdateChip() {
	const [state, setState] = useState(null);
	const [open, setOpen] = useState(false);
	const poller = useRef(null);
	const [copied, setCopied] = useState(null);
	const restartAfter = useRef(false);
	const { projectDirty, exportStatus, recState } = useStudioShell() ?? {};
	const agentRunning = useSyncExternalStore(subscribeAgentTurns, agentTurnRunning, () => false);
	const blocked = updateBlocked({ agentRunning, exportStatus, recState });
	const dirty = useRef(projectDirty);
	useEffect(() => { dirty.current = projectDirty; }, [projectDirty]);
	useEffect(() => {
		let reloaded = false;
		const instance = createUpdatePoller({
			onState: ({ state: next, info }) => {
				setState(next);
				// Decided once, when the new launcher answers: a saved project reloads, a dirty one asks first.
				if (next.view === "restarted" && !reloaded) {
					reloaded = true;
					// A task later, so this tab's update:restarted is handed over first.
					if (!reloadAfterRestart({ dirty: dirty.current, reload: () => setTimeout(() => window.location.reload(), 0) })) setOpen(true);
				}
				noteNoticeShown(next);
				noteUpdatePolled(info);
			},
		});
		poller.current = instance;
		return () => { instance.stop(); if (poller.current === instance) poller.current = null; };
	}, []);
	const view = state?.view ?? "hidden";
	const close = useCallback(() => setOpen(false), []);
	const dismiss = useCallback((action) => {
		if (!state?.latest) return;
		noteUpdateClicked(action, state.kind);
		poller.current?.dismiss(state.latest);
		setOpen(false);
	}, [state]);
	const update = useCallback(() => {
		if (state) noteUpdateClicked("update_now", state.kind);
		void poller.current?.update();
	}, [state]);
	const restart = useCallback(() => {
		if (state) noteUpdateClicked("restart", state.kind);
		void poller.current?.restart().then((outcome) => { if (outcome) noteUpdateRestarted(outcome); });
	}, [state]);
	// The pill's Update now asked for the whole update: restart once the install lands, if nothing is running.
	useEffect(() => {
		if (view !== "restart_needed" || !restartAfter.current) return;
		restartAfter.current = false;
		if (!blocked) restart();
	}, [view, blocked, restart]);
	const inline = useCallback(async () => {
		if (!state) return;
		if (state.actions.includes("update_now")) {
			if (blocked) return setOpen(true);
			restartAfter.current = true;
			return update();
		}
		noteUpdateClicked("copy_command", state.kind);
		setCopied((await copyText(state.command)) ? state.latest : null);
	}, [state, blocked, update]);
	if (view === "hidden") return null;
	const available = view === "available";
	const action = available && (state.actions.includes("update_now") || state.actions.includes("copy_command"));
	return (
		<span className="update-chip-wrap" data-update-view={view}>
			<button
				type="button"
				className="update-chip"
				data-testid="update-chip"
				data-update-view={view}
				aria-haspopup="dialog"
				aria-expanded={open}
				title={available && state.summary ? state.summary : undefined}
				onClick={() => setOpen((value) => !value)}
			>
				<i className="update-chip-dot" aria-hidden="true" />
				<span className="update-chip-text">{chipLabel(state)}</span>
				{available && (copied === state.latest || state.summary) && (
					<span className="update-chip-summary" data-testid="update-summary">
						{copied === state.latest ? ko("Now quit CozyClay in the terminal and paste it there", "이제 터미널에서 CozyClay를 종료하고 붙여넣으세요", "现在在终端中退出 CozyClay 并粘贴运行") : state.summary}
					</span>
				)}
			</button>
			{action && (
				<button type="button" className="update-chip-action" data-testid="update-inline" title={inlineTitle(state)} onClick={() => void inline()}>
					{inlineLabel(state, copied === state.latest)}
				</button>
			)}
			{view === "restart_needed" && (
				<button type="button" className="update-chip-action" data-testid="update-inline-restart" disabled={blocked} onClick={restart}>
					{ko("Restart now", "지금 다시 시작", "立即重启")}
				</button>
			)}
			{available && (
				<button
					type="button"
					className="update-chip-dismiss"
					data-testid="update-dismiss"
					aria-label={ko("Dismiss this version", "이 버전 알림 닫기", "忽略此版本")}
					title={ko("Dismiss this version", "이 버전 알림 닫기", "忽略此版本")}
					onClick={() => dismiss("dismiss")}
				>
					<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
				</button>
			)}
			{open && (
				<UpdateDialog
					state={state}
					onClose={close}
					onLater={() => dismiss("later")}
					onUpdate={update}
					onRestart={restart}
					onAction={(action) => noteUpdateClicked(action, state.kind)}
				/>
			)}
		</span>
	);
}
