import { useState } from "react";
import { ko } from "../locale.js";

const NAMES = {
	head: () => ko("Head", "머리", "头部"), torso: () => ko("Torso", "몸통", "躯干"),
	leftArm: () => ko("Left arm", "왼팔", "左臂"), rightArm: () => ko("Right arm", "오른팔", "右臂"),
	leftLeg: () => ko("Left leg", "왼다리", "左腿"), rightLeg: () => ko("Right leg", "오른다리", "右腿"),
};

export function MergeButton({ part = null, onMerge }) {
	return <button type="button" className="tl-part-merge" data-testid={part ? `pose-merge-${part}` : "pose-merge-all"} onClick={() => onMerge(part)}
		title={ko("Write these keys into the movement itself. The body goes on moving like this, the keys are gone, and new keys go on top.", "이 키들을 모션 자체에 병합해요. 움직임은 그대로 남고 키는 사라지며, 다음 키는 그 위에 새로 쌓여요.", "将这些关键帧合并到动作本身。动作保持不变，关键帧会清除，新的关键帧将叠加其上。")}>
		{part ? ko("Merge", "병합", "合并") : ko("Merge all", "모두 병합", "全部合并")}
	</button>;
}

/** A name for each part of the body that has keys. */
export function PartLabels({ parts: { rows, merge } }) {
	return rows.map(({ part }) => <span key={part} className="tl-track-subrow indent tl-part-label" data-pose-part={part}>
		<span className="tl-track-chip ik" data-lane-label={part}>{NAMES[part]()}</span>
		<MergeButton part={part} onMerge={merge} />
	</span>);
}

/** The keys of each part: a filled dot is a pose, a hollow one is where the body moves by itself again. Between the two the
 * pose comes in or goes out, so pulling a hollow dot away makes that longer. */
export function PartKeys({ parts: { rows, move, remove, rest }, at, frameAt, onJump }) {
	const [drag, setDrag] = useState(null);
	const stop = event => { event.preventDefault(); event.stopPropagation(); };
	const press = (event, part, frame) => {
		if (event.button !== 0) return;
		stop(event);
		event.currentTarget.setPointerCapture(event.pointerId);
		setDrag({ part, from: frame, to: frame, copy: event.altKey });
	};
	const release = () => {
		if (!drag) return;
		setDrag(null);
		if (drag.to === drag.from) onJump(drag.from);
		else move(drag.part, drag.from, drag.to, drag.copy);
	};
	return rows.map(({ part, dots }, row) => {
		const held = drag?.part === part ? drag : null;
		const shown = dots.map((dot, i) => {
			if (!held || held.copy || dot.frame !== held.from) return dot;
			// it stops where the edit will stop: one frame short of its neighbours
			return { ...dot, frame: Math.max((dots[i - 1]?.frame ?? -1) + 1, Math.min((dots[i + 1]?.frame ?? Infinity) - 1, held.to)) };
		});
		if (held?.copy && held.to !== held.from) shown.push({ rest: dots.find(dot => dot.frame === held.from).rest, frame: held.to, copy: true });
		const inOrder = shown.slice().sort((a, b) => a.frame - b.frame);
		return <span key={part} className="tl-part-row" data-pose-part={part} style={{ "--row": row }} onPointerDown={event => {
			if (event.button !== 0 || event.target !== event.currentTarget) return;
			stop(event);
			if (event.shiftKey) rest(part, frameAt(event)); else onJump(frameAt(event));
		}} title={ko("Shift-click: from here the body moves by itself again", "Shift-클릭: 여기부터 원래 움직임으로 돌아가요", "Shift+点击：从此处恢复原有动作")}>
			{inOrder.slice(1).map((dot, i) => {
				const from = inOrder[i];
				if (from.rest && dot.rest) return null;
				return <i key={i} className="tl-part-span" data-ease={from.rest || dot.rest || undefined} style={{ "--tl-f": at(from.frame), "--tl-f2": at(dot.frame) }}>
					{held && <small>{dot.frame - from.frame}f</small>}
				</i>;
			})}
			{shown.map((dot, i) => <span key={dot.copy ? "copy" : i} className="tl-part-key" data-rest={dot.rest || undefined} data-frame={dot.frame} style={{ "--tl-f": at(dot.frame) }}
				title={dot.rest ? ko(`Frame ${dot.frame}: the body moves by itself here. Drag to make the blend longer or shorter, right-click to remove`, `${dot.frame}프레임: 여기서는 원래 움직임이에요. 끌면 보간 구간이 길어지거나 짧아지고, 우클릭하면 지워져요`, `第 ${dot.frame} 帧：此处为原有动作。拖动可调整过渡长度，右键删除`)
					: ko(`Pose at frame ${dot.frame}. Drag to move it, Alt-drag to copy it, right-click to remove`, `${dot.frame}프레임 포즈. 끌면 옮기고, Alt를 누른 채 끌면 복사하고, 우클릭하면 지워져요`, `第 ${dot.frame} 帧姿势。拖动移动，按住 Alt 拖动复制，右键删除`)}
				onPointerDown={event => press(event, part, dot.frame)} onPointerMove={event => { if (drag) setDrag({ ...drag, to: frameAt(event) }); }}
				onPointerUp={release} onPointerCancel={() => setDrag(null)} onContextMenu={event => { stop(event); remove(part, dot.frame); }} />)}
		</span>;
	});
}
