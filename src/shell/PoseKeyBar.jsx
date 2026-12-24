// The Sequencer's key bar: the timeline length (every mode), and in Pose mode Key (K) / Unkey (Shift+K) at the playhead and
import { useContext, useEffect, useRef, useState } from "react";
import { AppContext } from "../app-context.js";
import { ko } from "../locale.js";
import { placementOf } from "../motion/placement-keys.js";
import { applyBreakdownPose, breakdownNeighbors, breakdownPlacement, restoreLocalRig, snapshotLocalRig } from "../motion/pose-breakdown.js";
import { useStudioShell } from "./studio-shell-context.js";
import { registerPoseKeyer, setPoseGhosts, usePoseGhosts } from "../motion/pose-key-door.js";

export default function PoseKeyBar({ frame, frameCount, poseMode, keyedFrames = [], characterId: activeId = null }) {
	const app = useContext(AppContext);
	// the field shows the timeline's length unless the user is typing a new one (null: not editing)
	const [typed, setDraft] = useState(null), [status, setStatus] = useState("");
	const [breakdownWeight, setBreakdownWeight] = useState(0.5);
	const { autoKey, setAutoKey, poseRig, setTlFrame } = useStudioShell();
	const ghosts = usePoseGhosts();
	const draft = typed ?? String(frameCount);
	const say = text => { setStatus(text); app?.notify?.(text); };
	const motion = () => app.storeDomain("motion"), characterId = () => activeId;
	const entry = () => app.storeDomain("cast").read().find(row => row.id === characterId()) ?? {};
	const run = async (id, args) => { const receipt = await app.bus.run(id, args); if (!receipt?.ok) throw new Error(receipt?.message ?? `${id} failed`); return receipt; };

	const setLength = () => {
		const value = Math.round(Number(draft));
		setDraft(null);
		if (!Number.isFinite(value) || value === frameCount) return;
		run("shot.setTimeline", { frameCount: Math.max(24, Math.min(28800, value)) }).catch(error => say(error.message));
	};
	// The pose on screen, keyed at `at` (the playhead, or the frame pressed on the Body lane).
	const key = (at = frame) => {
		try {
			const id = characterId(), keys = motion().layer(id).ikKeys;
			motion().keyAll(id, at, placementOf(entry(), keys, at));
			say(ko(`Pose and placement keyed at frame ${at}`, `${at}프레임에 포즈와 위치를 키로 저장했어요`, `已在第 ${at} 帧为姿势和位置设置关键帧`));
			return true;
		} catch (error) { say(error.message); return false; }
	};
	const unkey = () => {
		if (!keyedFrames.includes(frame)) return;
		run("ik.removeKey", { characterId: characterId(), frame }).then(() => say(ko(`Key at frame ${frame} removed`, `${frame}프레임 키를 지웠어요`, `已删除第 ${frame} 帧的关键帧`)), error => say(error.message));
	};
	const breakdown = () => {
		const neighbors = breakdownNeighbors(keyedFrames, frame), owner = motion();
		if (!neighbors) return;
		try {
			const id = characterId(), rig = poseRig;
			if (!rig) throw new Error(ko("The character rig is not loaded.", "인물 리그가 로드되지 않았어요.", "角色的骨骼尚未加载。"));
			const keys = owner.layer(id).ikKeys, current = snapshotLocalRig(rig);
			owner.poseRigAt(id, neighbors.before);
			const before = snapshotLocalRig(rig);
			owner.poseRigAt(id, neighbors.after);
			const after = snapshotLocalRig(rig);
			owner.poseRigAt(id, frame);
			restoreLocalRig(rig, current);
			applyBreakdownPose(rig, before, after, breakdownWeight);
			const at = breakdownPlacement(placementOf(entry(), keys, neighbors.before), placementOf(entry(), keys, neighbors.after), breakdownWeight);
			owner.keyAll(id, frame, at);
			say(ko(`Breakdown keyed at frame ${frame}`, `${frame}프레임에 브레이크다운 키를 저장했어요`, `已在第 ${frame} 帧设置中间姿势关键帧`));
		} catch (error) { owner.project?.(); say(error.message); }
	};
	const actions = useRef({});
	useEffect(() => { actions.current = { key, unkey }; });
	// A press on the Body lane's empty track keys the pose on screen there, then the playhead follows.
	useEffect(() => (poseMode ? registerPoseKeyer((at) => { if (!keyedFrames.includes(at) && actions.current.key(at)) setTlFrame?.(at); }) : undefined), [poseMode, keyedFrames, setTlFrame]);
	useEffect(() => {
		if (!poseMode) return undefined;
		// capture phase: in Pose mode K keys (the Sequencer's own K steps back otherwise)
		const onKey = e => {
			const el = document.activeElement;
			if (e.code !== "KeyK" || e.repeat || (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable))) return;
			e.preventDefault(); e.stopImmediatePropagation();
			if (e.shiftKey) actions.current.unkey(); else actions.current.key();
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, [poseMode]);

	return (
		<div className={`pose-key-bar${poseMode ? " posing" : ""}`} data-fid="pose_key_bar">
			<label title={ko("Timeline length in frames (24 fps)", "타임라인 길이(프레임, 24fps)")}>
				{ko("Frames", "프레임")}
				<input type="number" min={24} max={28800} value={draft} onChange={e => setDraft(e.target.value)} onBlur={setLength}
					onKeyDown={e => { if (e.key === "Enter") e.currentTarget.blur(); }} data-fid="timeline_frames" />
			</label>
			{poseMode && <>
				<button type="button" onClick={keyedFrames.includes(frame) ? unkey : () => key()} data-fid="pose_key"
					title={ko("Key the whole pose and the character's spot at the playhead (K; Shift+K removes)", "재생 위치에 전신 포즈와 위치를 키로 저장 (K, Shift+K로 삭제)")}>
					{keyedFrames.includes(frame) ? ko(`Unkey f${frame}`, `f${frame} 키 삭제`, `删除 f${frame} 关键帧`) : ko(`Key f${frame}`, `f${frame} 키`, `f${frame} 关键帧`)}
				</button>
				<button type="button" aria-pressed={autoKey} data-testid="pose-auto-key" onClick={() => setAutoKey(value => !value)}
					title={ko("Apply IK corrections as keys when each drag ends", "드래그가 끝날 때마다 IK 보정을 키로 적용")}>{ko(`Auto-key ${autoKey ? "on" : "off"}`, `오토 키 ${autoKey ? "켜짐" : "꺼짐"}`, `自动关键帧 ${autoKey ? "开" : "关"}`)}</button>
				<button type="button" aria-pressed={ghosts} data-testid="pose-ghosts" onClick={() => setPoseGhosts(!ghosts)}
					title={ko("Show every keyed pose as a faded ghost", "키로 저장한 포즈를 모두 흐린 고스트로 표시")}>{ko("Ghosts", "고스트")}</button>
				{breakdownNeighbors(keyedFrames, frame) && <>
				<label title={ko("Breakdown interpolation weight", "브레이크다운 보간 비율")}><span>{ko("Weight", "비율")}</span>
					<input type="range" min="0.1" max="0.9" step="0.05" value={breakdownWeight} onChange={event => setBreakdownWeight(Number(event.target.value))} />
					<output>{Math.round(breakdownWeight * 100)}%</output></label>
				<button type="button" onClick={breakdown} data-testid="pose-breakdown">{ko("Breakdown", "브레이크다운")}</button>
				</>}
				<span className="pose-key-count">{ko(`${keyedFrames.length} keyed`, `키 ${keyedFrames.length}개`, `${keyedFrames.length} 个关键帧`)}</span>
			</>}
			{status && <span className="pose-key-status" role="status">{status}</span>}
		</div>
	);
}
