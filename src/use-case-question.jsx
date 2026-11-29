import { useEffect, useState } from "react";

// Closed choices only (analytics USE_CASE_VALUES / TEAM_VALUES): no free text
// ever leaves the browser from this card.
const USE_CASES = Object.freeze([
	["animation", "Animation", "애니메이션", "动画"],
	["film", "Film / drama", "영화 / 드라마", "电影 / 剧集"],
	["game", "Game", "게임", "游戏"],
	["ad_mv", "Ad / music video", "광고 / 뮤직비디오", "广告 / 音乐视频"],
	["personal", "Personal project", "개인 프로젝트", "个人项目"],
	["other", "Something else", "기타", "其他"],
]);
const TEAMS = Object.freeze([
	["team", "With a team or company", "팀이나 회사와 함께", "与团队或公司一起"],
	["solo", "On my own", "혼자서", "独自一人"],
]);

/**
 * One optional question after the first successful export (#466). Two taps:
 * what the export is for, then team or solo. Closing it at any point counts as
 * a skip, and the card never comes back on this browser profile.
 */
export default function UseCaseQuestion({ open, isKo, isZh, onAnswer }) {
	const [useCase, setUseCase] = useState(null);
	const label = (en, korean, chinese) => (isKo ? korean : isZh ? chinese : en);
	useEffect(() => {
		if (!open) setUseCase(null);
	}, [open]);
	if (!open) return null;
	const close = () => onAnswer(useCase ?? "skip", "skip");
	return (
		<section
			className="use-case-ask"
			role="dialog"
			aria-modal="false"
			aria-labelledby="use-case-ask-title"
			onKeyDown={(event) => {
				if (event.key === "Escape") close();
			}}
		>
			<div className="use-case-ask-head">
				<strong id="use-case-ask-title">{label("Quick question (optional)", "간단한 질문 (선택)", "简短提问（可选）")}</strong>
				<button type="button" className="use-case-ask-close" aria-label={label("Close", "닫기", "关闭")} onClick={close}>
					×
				</button>
			</div>
			<p className="use-case-ask-prompt">
				{useCase
					? label("Who are you making it with?", "누구와 함께 만드나요?", "你和谁一起制作？")
					: label("What are you making with CozyClay?", "CozyClay로 무엇을 만드나요?", "你用 CozyClay 制作什么？")}
			</p>
			<div className="use-case-ask-choices" role="group" aria-label={useCase ? label("Team or solo", "팀 또는 혼자", "团队或个人") : label("Use case", "용도", "用途")}>
				{(useCase ? TEAMS : USE_CASES).map(([value, en, korean, chinese]) => (
					<button
						key={value}
						type="button"
						onClick={() => (useCase ? onAnswer(useCase, value) : setUseCase(value))}
					>
						{label(en, korean, chinese)}
					</button>
				))}
			</div>
			<p className="use-case-ask-note">{label("Anonymous. Only the choice is sent.", "익명입니다. 선택한 항목만 전송됩니다.", "匿名。仅发送所选项。")}</p>
		</section>
	);
}
