import { useEffect, useRef, useState } from "react";
import { useStudioShell } from "./studio-shell-context.js";
import { ko } from "../locale.js";
import { appVersion } from "../app-version.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";
import "./topbar.css";

const BUSY = ["preparing", "encoding", "finalizing"];
const PASSING = ["completed", "cancelled"], PASSING_MS = 6000;

export default function StatusBar() {
	const { exportStatus, exportPhaseLabel, resultOpen, recState } = useStudioShell();
	// A frame export's status is already shown inside its result dialog.
	const [closed, setClosed] = useState(false), phase = exportStatus?.phase;
	const exportShown = exportStatus && !closed && !(resultOpen && exportStatus.kind === "frame");
	useEffect(() => {
		const timer = PASSING.includes(phase) ? setTimeout(() => setClosed(true), PASSING_MS) : null;
		return () => { clearTimeout(timer); setClosed(false); };
	}, [phase]);
	return (<>
		{exportShown && <footer className="brandbar v2-statusbar statusbar-float">
			<ExportStatus status={exportStatus} label={exportPhaseLabel} recording={recState === "recording"} onClose={() => setClosed(true)} />
		</footer>}
		<SceneLine />
	</>);
}

/** The window's last line: whether the work is kept, and how much of it there is. */
function SceneLine() {
	const { saveStatus, sceneObjects, characters, shots, tlFrameCount, tlFps } = useStudioShell();
	const people = characters.length, things = sceneObjects.length, cuts = shots.length;
	return (
		<div className="scene-line">
			<SaveState status={saveStatus} />
			<span className="scene-line-facts">
				{people > 0 && <span>{ko(`${people} character${people === 1 ? "" : "s"}`, `인물 ${people}`, `角色 ${people}`)}</span>}
				<span>{ko(`${things} object${things === 1 ? "" : "s"}`, `오브젝트 ${things}`, `对象 ${things}`)}</span>
				<span>{ko(`${cuts} shot${cuts === 1 ? "" : "s"}`, `샷 ${cuts}`, `镜头 ${cuts}`)}</span>
				<span>{(tlFrameCount / tlFps).toFixed(1)}{ko("s", "초", "秒")} · {tlFps} fps</span>
				<span>{appVersion()}</span>
			</span>
		</div>
	);
}

function ExportStatus({ status, label, recording, onClose }) {
	const { phase, kind, message, completedFrames, frameCount, stage, cancellable, retryable, handedOff, cancel, retry } = status;
	const busy = BUSY.includes(phase);
	const detail = [
		message,
		retryable && ko("Retry keeps the original shot, camera, range and settings; it does not change your edits.", "다시 시도하면 원래 샷·카메라·범위·설정을 사용하며 편집 내용은 바꾸지 않아요."),
		handedOff > 0 && ko(`${handedOff} file${handedOff === 1 ? " was" : "s were"} already handed off; Retry skips ${handedOff === 1 ? "it" : "them"}.`, `파일 ${handedOff}개는 이미 넘겼어요. 다시 시도하면 그 파일은 건너뛰어요.`, `已交付 ${handedOff} 个文件；重试会跳过这些文件。`),
		busy && stage === "mux" && ko("Finalizing MP4; this stage cannot be interrupted.", "MP4 마무리 중이에요. 이 단계는 중단할 수 없어요."),
	].filter(Boolean).join(" ");
	return (
		<section
			className="export-status statusbar-export"
			data-testid="export-status"
			data-phase={phase}
			data-kind={kind}
			role="status"
			aria-live="polite"
			aria-atomic="true"
			title={detail || undefined}
		>
			<strong className="statusbar-export-phase">{label(phase)}{status.label ? ` · ${status.label}` : ""}</strong>
			{busy && frameCount > 0 && (
				<>
					<progress aria-label={label(phase)} max={frameCount} value={completedFrames} />
					<span className="statusbar-export-count">{completedFrames}/{frameCount}</span>
				</>
			)}
			{!busy && message && <span className="statusbar-export-message">{message}</span>}
			{busy && cancellable && (
				<button type="button" className="statusbar-action" data-testid="export-cancel" onClick={cancel}>
					{ko("Cancel", "취소")}
				</button>
			)}
			{retryable && (
				<button type="button" className="statusbar-action" data-testid="export-retry" disabled={recording} onClick={() => void retry()}>
					{ko("Retry", "재시도")}
				</button>
			)}
			{!busy && (
				<button type="button" className="statusbar-action statusbar-close" data-testid="export-status-close" aria-label={ko("Close", "닫기")} title={ko("Close", "닫기")} onClick={onClose}>
					<ToolLabel icon="cancel" />
				</button>
			)}
		</section>
	);
}

function relativeTime(ms) {
	const minutes = Math.floor(ms / 60000);
	if (minutes < 1) return ko("just now", "방금");
	if (minutes < 60) return ko(`${minutes} min ago`, `${minutes}분 전`, `${minutes} 分钟前`);
	const hours = Math.floor(minutes / 60);
	return ko(`${hours} h ago`, `${hours}시간 전`, `${hours} 小时前`);
}

// "Saved 2 min ago" once a save completes in this session; otherwise the
// project's own save state (Unsaved changes, Saving…, Save failed, Not saved).
function SaveState({ status }) {
	const [savedAt, setSavedAt] = useState(null);
	const [now, setNow] = useState(() => Date.now());
	const previous = useRef(status.state);
	useEffect(() => {
		if (previous.current === "saving" && status.state === "saved") setSavedAt(Date.now());
		if (status.dirty) setSavedAt(null);
		previous.current = status.state;
	}, [status.state, status.dirty]);
	useEffect(() => {
		if (savedAt === null) return undefined;
		setNow(Date.now());
		const timer = setInterval(() => setNow(Date.now()), 30000);
		return () => clearInterval(timer);
	}, [savedAt]);
	const text = savedAt !== null && status.state === "saved" && !status.dirty
		? ko(`Saved ${relativeTime(now - savedAt)}`, `저장됨 · ${relativeTime(now - savedAt)}`, `已保存 · ${relativeTime(now - savedAt)}`)
		: status.text;
	return (
		<span
			className={"project-save-status status-" + status.state}
			data-testid="project-save-status"
			data-dirty={status.dirty ? "true" : undefined}
			role="status"
			aria-live="polite"
		>
			{text}
		</span>
	);
}
