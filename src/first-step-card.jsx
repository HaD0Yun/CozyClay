// The first-step card (#1443, first-step.js has the rules): one small card beside the figure on a first open.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ko } from "./locale.js";
import { FIRST_STEP_ACTIONS, firstStepSpot, isOrbitDrag, markFirstStepDone } from "./first-step.js";
import { noteGuideDismissed, noteGuideOpened, noteGuideStep } from "./guide-telemetry.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import "./first-step-card.css";

const MODE = "first_step";

function openArea(doc) {
	const edge = (selector, side) => doc.querySelector(selector)?.getBoundingClientRect()?.[side];
	const width = globalThis.innerWidth ?? 1280, height = globalThis.innerHeight ?? 800;
	return { left: edge(".studio-left-column", "right") ?? 0, right: edge(".studio-right-column", "left") ?? width, top: edge(".viewport-titlebar", "bottom") ?? 0, bottom: edge(".studio-dock-slot", "top") ?? height };
}

export default function FirstStepCard({ onClose }) {
	const shell = useStudioShell();
	const card = useRef(null), latest = useRef(shell);
	const [spot, setSpot] = useState(null);
	useEffect(() => { latest.current = shell; });
	useEffect(() => { noteGuideOpened(MODE); }, []);
	const finish = (action) => {
		markFirstStepDone();
		if (action) noteGuideStep(MODE, FIRST_STEP_ACTIONS[action], FIRST_STEP_ACTIONS[action]);
		else noteGuideDismissed(MODE, 1);
		onClose();
	};
	const finishRef = useRef(finish);
	useEffect(() => { finishRef.current = finish; });
	// Placed beside the figure, and again when the window or the columns change size.
	useLayoutEffect(() => {
		const place = () => {
			const box = card.current?.getBoundingClientRect();
			if (box) setSpot(firstStepSpot(openArea(document), { width: box.width, height: box.height }));
		};
		place();
		window.addEventListener("resize", place);
		return () => window.removeEventListener("resize", place);
	}, []);
	// Orbit is the one action the card cannot do for you: a drag on the 3D view ends it. So do posing and typing to the
	// agent by any other door (the tab, the 2 key, the composer).
	useEffect(() => {
		let start = null;
		const down = (event) => { start = event.button === 0 && event.target instanceof Element && event.target.closest(".viewport canvas") ? { x: event.clientX, y: event.clientY } : null; };
		const move = (event) => { if (start && isOrbitDrag(start, { x: event.clientX, y: event.clientY })) { start = null; finishRef.current("orbit"); } };
		const up = () => { start = null; };
		const typed = (event) => { if (event.target instanceof Element && event.target.closest(".agent-input")) finishRef.current("agent"); };
		window.addEventListener("pointerdown", down, true);
		window.addEventListener("pointermove", move, true);
		window.addEventListener("pointerup", up, true);
		window.addEventListener("input", typed, true);
		return () => {
			window.removeEventListener("pointerdown", down, true);
			window.removeEventListener("pointermove", move, true);
			window.removeEventListener("pointerup", up, true);
			window.removeEventListener("input", typed, true);
		};
	}, []);
	useEffect(() => { if (shell?.workflowMode === "pose") finishRef.current("pose"); }, [shell?.workflowMode]);
	const pose = () => { latest.current?.selectWorkflowMode?.("pose"); };
	const ask = () => {
		if (!latest.current?.agentOpen) latest.current?.toggleAgent?.();
		finish("agent");
		setTimeout(() => document.querySelector(".agent-input")?.focus(), 120);
	};
	const body = (
		<aside ref={card} className="first-step-card" data-testid="first-step-card" aria-label={ko("Try one thing", "하나만 해 보세요", "先试一件事")} style={spot ? { left: spot.left, top: spot.top } : { visibility: "hidden" }}>
			<div className="first-step-head">
				<strong>{ko("Try one thing", "하나만 해 보세요", "先试一件事")}</strong>
				<button type="button" className="first-step-close" aria-label={ko("Close", "닫기", "关闭")} onClick={() => finish(null)}>×</button>
			</div>
			<p className="first-step-row first-step-orbit">{ko("Drag the empty floor to look around", "빈 바닥을 드래그해 둘러보세요", "拖动空白地面来环视")}</p>
			<button type="button" className="first-step-row first-step-action" data-first-step="pose" onClick={pose}>{ko("Pose the figure", "인형 포즈 잡기", "给人偶摆姿势")}<kbd>2</kbd></button>
			<button type="button" className="first-step-row first-step-action" data-first-step="agent" onClick={ask}>{ko("Ask the agent for a motion", "에이전트에게 동작 요청하기", "让智能体生成动作")}</button>
		</aside>
	);
	return globalThis.document ? createPortal(body, globalThis.document.body) : body;
}
