import { useEffect, useRef, useState } from "react";
import { poseThumbnail, warmThumbnailModels } from "./pose-thumbs.js";
import { ko } from "./locale.js";

/** Pose tile preview: generated lazily per model+pose and cached for the
 * session (see pose-thumbs.js); a pose that carries a thumb keeps it. */
function PoseThumb({ model, pose, alt }) {
	const [url, setUrl] = useState(pose.thumb ?? null);
	useEffect(() => {
		if (pose.thumb) {
			setUrl(pose.thumb);
			return undefined;
		}
		let live = true;
		setUrl(null);
		poseThumbnail(model, pose).then((generated) => {
			if (live) setUrl(generated);
		}).catch(() => {});
		return () => { live = false; };
	}, [model, pose]);
	return url ? <img src={url} alt={alt} /> : <div className="tile-blank" />;
}

// Warm the thumbnail rigs while the studio sits idle: the first pose-studio
// open then pays no FBX parse. Both shipped models, one idle render each.
let thumbnailsWarmed = false;
export function warmPoseThumbnails() {
	if (thumbnailsWarmed) return;
	thumbnailsWarmed = true;
	warmThumbnailModels(["y-bot-tpose", "x-bot-tpose"]);
}

/**
 * Pose Studio overlay panel. `poses` is the list the caller owns; every pose
 * has `{ id, label, bones }`. The tile entry animation cascades with the same
 * stagger as the reference.
 */
export function PoseStudioPanel({ subject, model, poses, selectedId, onSelect, onApply, onReset, onClose, closing, motionActive = false, ikCorrection = false, docked = false }) {
	const poseLabelsKo = {
		"T-pose": ko("T-pose", "T 포즈"),
		Relaxed: ko("Relaxed", "편안한 자세"),
		Contrapposto: ko("Contrapposto", "콘트라포스토"),
		Walking: ko("Walking", "걷는 자세"),
		Seated: ko("Seated", "앉은 자세"),
		"Arms crossed": ko("Arms crossed", "팔짱"),
		Pointing: ko("Pointing", "가리키기"),
		"Hands on hips": ko("Hands on hips", "허리에 손"),
		"Looking back": ko("Looking back", "뒤돌아보기"),
		"Hands up": ko("Hands up", "손 올리기"),
		Wave: ko("Wave", "손 흔들기"),
		Thinking: ko("Thinking", "생각하기"),
		Crouch: ko("Crouch", "웅크리기"),
		Kneel: ko("Kneel", "무릎 꿇기"),
		Run: ko("Run", "달리기"),
		Jump: ko("Jump", "점프"),
	};
	const categoryLabelsKo = {
		all: ko("All", "전체"),
		basic: ko("Basic", "기본"),
		gesture: ko("Gesture", "제스처"),
		action: ko("Action", "동작"),
		floor: ko("Floor", "바닥"),
	};
	const displayPoseLabel = (pose) => poseLabelsKo[pose.label] ?? pose.label;
	const poseCategory = (pose) => pose.category ?? "basic";
	const [category, setCategory] = useState("all");
	// The apply button reads the ref, so a click straight after picking a tile
	// applies that tile even before the parent re-renders with the new id.
	const selectedIdRef = useRef(selectedId);
	useEffect(() => {
		selectedIdRef.current = selectedId;
	}, [selectedId]);
	const selectPose = (id) => {
		selectedIdRef.current = id;
		onSelect(id);
	};
	const categories = ["all", ...new Set(poses.map(poseCategory))];
	const visiblePoses = category === "all" ? poses : poses.filter((pose) => poseCategory(pose) === category);
	return (
		<div className={"pose-studio" + (docked ? " docked" : "") + (closing ? " closing" : "")}>
			<div className="studio-head">
				<span>{ko(`Pose Studio · Character ${subject}`, `포즈 스튜디오 · 인물 ${subject}`, `姿势工作室 · 角色 ${subject}`)}</span>
				<button type="button" className="x" onClick={onClose} aria-label={ko("Close pose studio", "포즈 스튜디오 닫기")}>
					✕
				</button>
			</div>
			{motionActive && (
				<p className="studio-hint" data-pose-motion-warning role="status">
					{ikCorrection
						? ko("Pose mode is on — applying keys the pose as a full-body correction at the current frame; the motion stays.", "포즈 모드가 켜져 있어요 — 적용하면 현재 프레임에 전신 보정 키로 들어가고, 모션은 그대로 유지됩니다.")
						: ko("A sample motion is moving the character — applying a pose clears it and returns to the blocking pose.", "현재 샘플 모션이 인물을 움직이고 있어요. 포즈를 적용하면 샘플 모션이 지워지고 블로킹 포즈로 돌아가요.")}
				</p>
			)}
			<div className="studio-actions">
				<button type="button" className="btn primary full" data-pose-apply onClick={() => onApply(selectedIdRef.current)}>
					{motionActive
						? (ikCorrection ? ko("Key pose as IK correction", "포즈를 IK 보정 키로 적용") : ko("Clear motion and apply pose", "모션 지우고 포즈 적용"))
						: ko("Apply pose", "포즈 적용")}
				</button>
				<button type="button" className="btn ghost full" onClick={onReset}>
					{ko("Reset pose", "포즈 초기화")}
				</button>
			</div>
			{categories.length > 2 && (
				<div className="studio-filters" aria-label={ko("Pose categories", "포즈 카테고리")}>
					{categories.map((id) => (
						<button
							type="button"
							key={id}
							className={"btn ghost" + (id === category ? " active" : "")}
							aria-pressed={id === category}
							onClick={() => setCategory(id)}
						>
							{categoryLabelsKo[id] ?? id}
						</button>
					))}
				</div>
			)}
			<PoseTileGrid
				poses={visiblePoses}
				model={model}
				selectedId={selectedId}
				onSelect={selectPose}
				categoryOf={poseCategory}
				labelOf={displayPoseLabel}
			/>
		</div>
	);
}

/**
 * The pose tiles themselves, without the studio around them.
 *
 * The Inspector shows the same library as the studio panel, so choosing a pose
 * is the same act in both places: see the shape, click the shape. A dropdown
 * of names cannot do that — a pose read out of a photograph is recognisable
 * only by how the body looks.
 */
export function PoseTileGrid({
	poses,
	model,
	selectedId,
	onSelect,
	categoryOf = () => "basic",
	labelOf = (pose) => pose.label,
}) {
	return (
			<div className="pose-grid">
				{poses.map((pose, index) => (
					<button
						type="button"
						key={pose.id}
						className={"pose-tile" + (pose.id === selectedId ? " active" : "")}
						data-pose-id={pose.id}
						data-pose-category={categoryOf(pose)}
						style={{ animationDelay: `${0.04 + index * 0.028}s` }}
						onClick={() => onSelect(pose.id)}
					>
						<PoseThumb model={model} pose={pose} alt={labelOf(pose)} />
						<span>{labelOf(pose)}</span>
					</button>
				))}
			</div>
	);
}
