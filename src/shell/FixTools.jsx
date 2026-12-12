// Fix and tell, on the IK keys row's header in Pose mode when the character has an installed take (the key bar above is
// full: its controls already overflow it): Fix mode (a pose drag makes a correction
// island at that frame, on the kernel: cc-pose bind/fix_rows.rs), A/B (the take alone or with its fixes; the fixed view also ghosts
// the original pose, fix-original-ghost.jsx) and Send fixes (one composer chip per island, on the annotation marks
// pipeline of context-chips.js: Send carries each as a structured `fix` mark plus its own before | after still and arms
// the range guard over every island's frames; the pose, deltas and picture are the kernel's, kernel/fix-kernel.js).
// Icon-sized.
import { useContext, useEffect, useSyncExternalStore } from "react";
import { FiCheck, FiSend, FiTool } from "react-icons/fi";
import { AppContext } from "../app-context.js";
import { ko } from "../locale.js";
import { fixView, setFixMode, setFixView, useFixMode, useFixView } from "../motion/fix-door.js";
import { islandsOf } from "../kernel/motion-kernel.js";
import { fixDeltas, fixStill, readFix } from "../kernel/fix-kernel.js";
import { addMark } from "../context-chips.js";
import { characterHit } from "../context-chip-actions.js";
import { mergeNotice } from "../motion/TimelineFixIslands.jsx";
import { useStudioShell } from "./studio-shell-context.js";
import "./fix-tools.css";

const none = () => () => {};

const BODY = () => ({ hips: ko("Hips", "골반", "髋部"), spine: ko("Spine", "척추", "脊柱"), chest: ko("Chest", "가슴", "胸部"), neck: ko("Neck", "목", "颈部"), head: ko("Head", "머리", "头部"),
	leftHand: ko("Left hand", "왼손", "左手"), rightHand: ko("Right hand", "오른손", "右手"), leftFoot: ko("Left foot", "왼발", "左脚"), rightFoot: ko("Right foot", "오른발", "右脚"),
	leftShoulder: ko("Left shoulder", "왼쪽 어깨", "左肩"), rightShoulder: ko("Right shoulder", "오른쪽 어깨", "右肩") });
const FINGERS = () => ({ Thumb: ko("thumb", "엄지", "拇指"), Index: ko("index finger", "검지", "食指"), Middle: ko("middle finger", "중지", "中指"), Ring: ko("ring finger", "약지", "无名指"), Pinky: ko("little finger", "새끼손가락", "小指") });

/** "Left hand", "Hips", "Left index finger 2" for an IK track id. */
function trackLabel(track) {
	const body = BODY()[track];
	if (body) return body;
	const match = /^(left|right)(Thumb|Index|Middle|Ring|Pinky)(\d)$/.exec(track);
	if (!match) return track;
	return `${match[1] === "left" ? ko("Left", "왼쪽", "左") : ko("Right", "오른쪽", "右")} ${FINGERS()[match[2]]} ${match[3]}`;
}

/** Put one chip per fix island of `characterId` in the composer (fix-send.js sendFixes). Returns how many. */
async function sendFixes(app, characterId) {
	const owner = app.storeDomain("motion"), row = owner?.read().find((entry) => entry.id === characterId);
	if (!owner || !row) return 0;
	const islands = islandsOf(row.ikKeys, owner.motionFor(characterId)?.frames ?? Infinity), hit = characterHit(characterId);
	let count = 0;
	for (const island of islands) {
		const read = readFix({ characterId, frame: island.frame, track: island.tracks[0], shown: fixView() });
		const still = await fixStill({ characterId, before: read.before?.rig, after: read.after?.rig });
		const label = `${ko("Fix", "보정", "修正")} f${island.start}–${island.end} · ${island.tracks.map(trackLabel).join(", ")}`;
		const [x, y, z] = read.anchor ?? [];
		const mark = addMark({ kind: "fix", key: `fix:${characterId}:${island.id}`, label, hit, points: [], frame: island.frame,
			range: { frameStart: island.start, frameEnd: island.end }, takeId: island.takeId, bones: island.tracks, deltaDeg: fixDeltas(row.ikKeys, island.frame),
			pose: { before: { bones: read.before?.bones ?? {} }, after: { bones: read.after?.bones ?? {} } }, local: { ...(read.anchor ? { anchor: { x, y, z } } : {}), ...(still ? { still } : {}) } });
		if (mark) count += 1;
	}
	return count;
}

/** Merge all on the kernel's Pose mode (pose-kernel.js mergeFix): { merged, left }, or null with the refusal told. */
function mergeAll(app) {
	if (app?.poseKernel?.ready()) return app.poseKernel.mergeFix(null);
	app?.notify?.(ko("The scene kernel is not running in this page.", "이 페이지에서 장면 커널이 실행되고 있지 않아요.", "此页面中场景内核未运行。"));
	return null;
}

/** Show the take alone ("original") or with its fixes, on every live character, and re-pose the playhead. */
function showView(app, view) {
	setFixView(view);
	const owner = app.storeDomain("motion");
	for (const state of owner?.liveIkStates().values() ?? []) state.fixView = view;
	owner?.project?.();
}

export function FixTools() {
	const app = useContext(AppContext), shell = useStudioShell(), characterId = shell?.activeChar?.id ?? null;
	const owner = app?.storeDomain?.("motion") ?? null;
	const row = useSyncExternalStore(owner?.documentStore.subscribe ?? none, () => owner?.read().find((entry) => entry.id === characterId) ?? null);
	const mode = useFixMode(), view = useFixView();
	// Leaving Pose mode (or the take) puts the fixes back on screen; already showing them, it re-poses nothing.
	useEffect(() => () => { if (app?.storeDomain && fixView() === "original") showView(app, "fixed"); }, [app]);
	if (!owner || !row?.take) return null;
	const islands = islandsOf(row.ikKeys).length, original = view === "original";
	const send = () => sendFixes(app, characterId).then((count) => {
		if (shell?.agentOpen === false) shell.toggleAgent?.();
		app.notify?.(ko(`${count} fix${count === 1 ? "" : "es"} added to the message`, `보정 ${count}개를 메시지에 담았어요`, `已将 ${count} 个修正加入消息`));
	}, (error) => app.notify?.(error.message));
	return (
		<span className="pose-fix-tools">
			<button type="button" className="pose-fix-icon" aria-pressed={mode} data-testid="fix-mode" onClick={() => setFixMode(!mode)}
				aria-label={ko("Fix mode", "보정 모드", "修正模式")}
				title={ko("Fix mode: a pose drag keys that body part at this frame, on its own row under IK keys. The first key eases in and out over 6 frames each side; more keys shape the motion between them", "보정 모드: 포즈를 끌면 그 파츠가 이 프레임에 키로 찍혀요 (IK 키 아래 파츠 줄). 첫 키는 양쪽 6프레임에 걸쳐 들어오고 빠지고, 키를 더 찍으면 그 사이 동작을 만들어요", "修正模式：拖动姿势会在此帧为该部位记录关键帧（IK 键下的部位行）。第一个关键帧前后各 6 帧渐入渐出；更多关键帧塑造其间的动作")}>
				<FiTool size={13} aria-hidden="true" />
			</button>
			<button type="button" className="pose-fix-icon" aria-pressed={original} data-testid="fix-ab" disabled={!islands} onClick={() => showView(app, original ? "fixed" : "original")}
				aria-label={ko("Compare with the original take", "원본 테이크와 비교", "与原始片段对比")}
				title={original ? ko("Showing the original take (A). Click to show it with your fixes (B)", "원본 테이크(A)를 보는 중. 클릭하면 보정한 버전(B)을 봐요", "正在显示原始片段 (A)。点击显示修正后的版本 (B)")
					: ko("Showing the take with your fixes (B), the original pose as a ghost. Click to show the original take (A)", "보정한 버전(B)을 보는 중, 원래 포즈는 고스트로 보여요. 클릭하면 원본 테이크(A)를 봐요", "正在显示修正后的片段 (B)，原始姿势显示为残影。点击显示原始片段 (A)")}>
				{original ? "A" : "B"}
			</button>
			<button type="button" className="pose-fix-icon" data-testid="fix-merge-all" disabled={!islands} onClick={() => { const merged = mergeAll(app); if (merged) app.notify?.(mergeNotice(merged)); }}
				aria-label={ko("Merge all keys into the motion", "키를 모두 모션에 병합", "将全部关键帧合并进动作")}
				title={ko("Merge all keys into the motion: the take's own frames take this motion and every row clears, so the next keys start a new layer over it. Undo brings the keys back", "키를 모두 모션에 병합: 테이크의 프레임 자체가 이 동작이 되고 줄이 모두 비워져서, 다음 키는 그 위에 새로 쌓여요. 실행 취소하면 키로 돌아와요", "将全部关键帧合并进动作：片段自身的帧变为此动作并清空所有行，之后的关键帧在其上新建一层。撤销可恢复关键帧")}>
				<FiCheck size={13} aria-hidden="true" />
			</button>
			<button type="button" className="pose-fix-icon" data-testid="fix-send" disabled={!islands} onClick={send}
				aria-label={ko("Send fixes to the agent", "보정을 에이전트에게 보내기", "将修正发送给代理")}
				title={ko("Send fixes: one chip per fix in the agent's message, with a before and after picture", "보정 보내기: 보정마다 칩 하나를 에이전트 메시지에 담고, 전후 사진을 붙여요", "发送修正：每个修正在代理消息中添加一个标签，并附上前后对比图")}>
				<FiSend size={13} aria-hidden="true" />
			</button>
		</span>
	);
}
