// The Sequencer's timeline length, and in Pose mode the tools in its head:  Key (K) / Unkey (Shift+K) at the playhead and
import { useContext, useEffect, useRef, useState } from "react";
import { AppContext } from "../app-context.js";
import { ko } from "../locale.js";
import { placementOf } from "../motion/placement-keys.js";
import { applyBreakdownPose, breakdownNeighbors, breakdownPlacement, restoreLocalRig, snapshotLocalRig } from "../motion/pose-breakdown.js";
import { useStudioShell } from "./studio-shell-context.js";
import { registerPoseKeyer, setPoseGhosts, usePoseGhosts } from "../motion/pose-key-door.js";

/** The timeline's length, beside the ruler. */
export default function TimelineLength({ frameCount }) {
	const app = useContext(AppContext);
	// the field shows the timeline's length unless the user is typing a new one (null: not editing)
	const [typed, setDraft] = useState(null), draft = typed ?? String(frameCount);
	const setLength = async () => {
		const value = Math.round(Number(draft));
		setDraft(null);
		if (!Number.isFinite(value) || value === frameCount) return;
		const receipt = await app.bus.run("shot.setTimeline", { frameCount: Math.max(24, Math.min(28800, value)) });
		if (!receipt?.ok) app.notify?.(receipt?.message ?? "shot.setTimeline failed");
	};
	return (
		<label className="timeline-length" title={ko("Timeline length in frames (24 fps)", "타임라인 길이(프레임, 24fps)")}>
			{ko("Frames", "프레임")}
			<input type="number" min={24} max={28800} value={draft} onChange={e => setDraft(e.target.value)} onBlur={setLength}
				onKeyDown={e => { if (e.key === "Enter") e.currentTarget.blur(); }} data-fid="timeline_frames" />
		</label>
	);
}

/** Everything for posing in one row: the key here, how keys are made and shown, the pose between two keys, and what holds the body. */
export function PoseTools({ frame, keyedFrames = [], characterId: activeId = null }) {
	const app = useContext(AppContext);
	const [breakdownWeight, setBreakdownWeight] = useState(0.5);
	const { autoKey, setAutoKey, footSnap, setFootSnap, bodyContact, setBodyContact, poseRig, setTlFrame } = useStudioShell();
	const ghosts = usePoseGhosts();
	const say = text => app?.notify?.(text);
	const motion = () => app.storeDomain("motion"), characterId = () => activeId;
	const entry = () => app.storeDomain("cast").read().find(row => row.id === characterId()) ?? {};
	const run = async (id, args) => { const receipt = await app.bus.run(id, args); if (!receipt?.ok) throw new Error(receipt?.message ?? `${id} failed`); return receipt; };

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
	useEffect(() => registerPoseKeyer((at) => { if (!keyedFrames.includes(at) && actions.current.key(at)) setTlFrame?.(at); }), [keyedFrames, setTlFrame]);
	useEffect(() => {
		// capture phase: in Pose mode K keys (the Sequencer's own K steps back otherwise)
		const onKey = e => {
			const el = document.activeElement;
			const removes = e.code === "Delete" || e.code === "Backspace";
			if (e.code !== "KeyK" && !removes || e.repeat || document.querySelector("[role=dialog], [role=menu]")
				|| (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && el.type !== "range" || el.isContentEditable))) return;
			e.preventDefault(); e.stopImmediatePropagation();
			// Delete takes the pose key at the playhead; the body it belongs to stays.
			if (e.shiftKey || removes) actions.current.unkey(); else actions.current.key();
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, []);

	const toggles = [
		{ id: "pose-auto-key", on: autoKey, set: setAutoKey, name: ko("Auto-key", "오토 키", "自动关键帧"), title: ko("Apply IK corrections as keys when each drag ends", "드래그가 끝날 때마다 IK 보정을 키로 적용") },
		{ id: "pose-ghosts", on: ghosts, set: () => setPoseGhosts(!ghosts), name: ko("Ghosts", "고스트"), title: ko("Show every keyed pose as a faded ghost", "키로 저장한 포즈를 모두 흐린 고스트로 표시") },
		{ id: "pose-foot-snap", on: footSnap, set: setFootSnap, name: ko("Foot snap", "발 스냅"), title: ko("Foot snap — keep the feet planted while you move the body (hips); the knees bend instead of the feet sinking through the floor", "발 스냅 — 몸(엉덩이)을 움직여도 발을 바닥에 고정합니다. 발이 바닥으로 가라앉는 대신 무릎이 구부러집니다") },
		{ id: "pose-contact", on: bodyContact, set: setBodyContact, name: ko("Contact", "접촉", "接触"), title: ko("Body contact — keep hands, knees, feet, head, and hips above the floor", "바닥 접촉 — 손, 무릎, 발, 머리, 엉덩이가 바닥 아래로 내려가지 않게 합니다") },
	];
	const keyed = keyedFrames.includes(frame);
	return (
		<div className="pose-tools" role="toolbar" aria-label={ko("Pose tools", "포즈 도구", "姿势工具")} data-fid="pose_key_bar">
			<button type="button" className="pose-key" onClick={keyed ? unkey : () => key()} data-fid="pose_key"
				title={ko("Key the whole pose and the character's spot at the playhead (K; Shift+K removes)", "재생 위치에 전신 포즈와 위치를 키로 저장 (K, Shift+K로 삭제)")}>
				<i aria-hidden="true" data-keyed={keyed || undefined} /><b>{keyed ? ko("Remove key", "키 삭제", "删除关键帧") : ko("Add key", "키 추가", "添加关键帧")}</b>
			</button>
			<span className="pose-toggles">{toggles.map(({ id, on, set, name, title }) => <button type="button" key={id} aria-pressed={on} data-testid={id} title={title} onClick={() => set(value => !value)}>{name}</button>)}</span>
			{breakdownNeighbors(keyedFrames, frame) && <span className="pose-between">
				<button type="button" onClick={breakdown} data-testid="pose-breakdown" title={ko("Key a pose between the two keys around the playhead", "재생 위치 앞뒤 두 키의 중간 포즈를 키로 저장", "在播放头前后两个关键帧之间添加中间姿势")}>{ko("Breakdown", "브레이크다운")}</button>
				<input type="range" min="0.1" max="0.9" step="0.05" value={breakdownWeight} aria-label={ko("Breakdown interpolation weight", "브레이크다운 보간 비율")}
					title={`${ko("Breakdown interpolation weight", "브레이크다운 보간 비율")} · ${Math.round(breakdownWeight * 100)}%`} onChange={event => setBreakdownWeight(Number(event.target.value))} />
			</span>}
		</div>
	);
}
