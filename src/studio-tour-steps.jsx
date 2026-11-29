// The first-open tour's content (studio-tour.jsx): five chapters, each a few steps the visitor finishes by doing them
// in the real Studio. A step is done when the Studio's own state says so (done(now, base): `now` is the state this
// render, `base` the state when the step began), never by a Next button, except the two agent demos, which are done
// when their stored result has played.
//
//   basics  look, walk, dolly, orbit (cozyclay:nav events), then pick the cube the tour put on the stage and move it
//   build   photo to 3D (demo-tutorial.jsx: the stand-in over the Agent box, a stored result)
//   motion  words to motion (the same, with the person's take; the camera is left to the visitor)
//   camera  the Camera tab, add a shot (the camera box), look through it, change the lens, change the aspect ratio
//   rail    stretch the shot over the take, draw a rail in the top view, refine it with its dots in the scene, play it through the shot camera
//   model   the stage is cleared to a new project, then the visitor opens Connect a model in the Agent panel and reads
//           what the list offers; its card ends the tour (a sign-in or a key is the visitor's own, never asked for)
//
// What a card says is in tour-step-words.jsx (and its help in tour-step-help.jsx); a step's `how` here is only the
// text for a target those have no words for (the model chapter's install and signed-out cards).
import { ko } from "./locale.js";
import { aimAtRail } from "./tour-rail-dots.jsx";
import { lengthSlack } from "./tour-step-help.jsx";
import { CAMERA_TUTORIAL_STEPS, TUTORIAL_BEACONS, WALK_KEYS } from "./camera-tutorial-steps.jsx";

export const CHAPTERS = [
	{ id: "basics", label: () => ko("Basics", "조작", "基本操作") },
	{ id: "build", label: () => ko("Build", "건물", "搭建") },
	{ id: "motion", label: () => ko("Motion", "모션", "动作") },
	{ id: "camera", label: () => ko("Camera", "카메라", "摄影机") },
	{ id: "rail", label: () => ko("Rail", "레일", "轨道") },
	{ id: "model", label: () => ko("Model", "모델", "模型") },
];

const camera = (kind) => CAMERA_TUTORIAL_STEPS.find((step) => step.kind === kind);
const fromCamera = (chapter, kind, done) => ({ chapter, id: kind, kind, label: () => camera(kind).label, where: camera(kind).where, how: camera(kind).how, done, beacons: TUTORIAL_BEACONS[kind] ?? [] });
const modeBeacon = (mode) => [{ role: `mode-${mode}`, selector: `.vp-mode-key[data-mode="${mode}"]`, absent: `.vp-mode-key[data-mode="${mode}"].active`, side: "bottom" }];

// the agent steps' card sits beside the Agent box (or the tutorial's stand-in over it), where the prompt goes
const AGENT_BOX = [{ role: "agent-box", selector: ".demo-composer, .studio-agent-inspector .agent-composer, .agent-composer", side: "left" }];
const moved = (now, base) => Object.entries(now.objects).some(([id, at]) => base.objects[id] && Math.hypot(at.x - base.objects[id].x, at.z - base.objects[id].z) > 0.05);
const railed = (shots) => shots.filter((shot) => shot.rail).length;
// a rail that was there when the step began and is not the same now (its marks moved, or its crane dots did)
const refined = (now, base) => now.shots.some((shot) => { const before = base.shots.find((entry) => entry.id === shot.id); return shot.rail && before?.rail && shot.railShape !== before.railShape; });

// the way into Connect a model, for the Agent panel's state: the install button on the hosted site (no agent server
// there), the signed-out card, the open menu's item, the menu button
const CONNECT_TARGETS = [
	{ role: "install", selector: ".agent-offline-install", side: "left" },
	{ role: "signed-out", selector: '.agent-state-card[data-agent-card="signed-out"]', side: "left" },
	{ role: "menu-item", selector: ".agent-menu-keys:not([disabled])", side: "left" },
	{ role: "menu", selector: ".agent-overflow-toggle", absent: ".agent-menu", side: "left" },
];
const CONNECT_HOW = {
	install: () => ko(<>To direct the agent with your own model, install CozyClay: the agent runs on your computer, and Connect a model is in this same panel there.</>,
		<>내 모델로 에이전트를 쓰려면 CozyClay를 설치하세요. 에이전트는 내 컴퓨터에서 실행되고, 설치한 앱의 이 패널에서 모델을 연결합니다.</>,
		<>想用自己的模型指挥智能体，请安装 CozyClay：智能体在你的电脑上运行，安装后在同一个面板里连接模型。</>),
	"signed-out": () => ko(<>The stage is a new, empty project now. Last, connect the model the agent runs on: <b>Sign in with ChatGPT</b>, or <b>Log in with another provider</b> for Claude, Gemini, an API key or your own server.</>,
		<>무대는 빈 새 프로젝트로 바뀌었습니다. 마지막으로 에이전트가 쓸 모델을 연결합니다. <b>Sign in with ChatGPT</b>를 누르거나, Claude·Gemini·API 키·내 서버는 <b>Log in with another provider</b>를 누르세요.</>,
		<>舞台已换成一个新的空项目。最后，连接智能体使用的模型：点击 <b>Sign in with ChatGPT</b>，或者用 <b>Log in with another provider</b> 连接 Claude、Gemini、API 密钥或你自己的服务器。</>),
};

// the provider list (agent-login.jsx) is long: the card first has the visitor narrow it with the search box, then
// points at the first row's button (Sign in with … for a subscription, the key field's Save for an API key)
const PROVIDER_TARGETS = [
	{ role: "search", selector: ".agent-login input[type=search]", absent: ".agent-login input[type=search]:not(:placeholder-shown)", side: "left" },
	{ role: "sign-in", selector: ".agent-login .agent-key-save", side: "left", reveal: ".agent-login" },
	{ role: "connect-list", selector: ".agent-login", side: "left" },
];

/** The model chapter begins on a clean stage: playback stops, the view leaves the shot camera, the tour's cube, cafe,
 *  person and rail go with a new project, and the Agent panel opens, as a first open without the tour would look. */
async function clearStage(shell) {
	shell?.setTlPlaying?.(false);
	shell?.setLookThroughShot?.(false);
	await shell?.runStudioAction?.("project.new", { name: ko("Untitled Project", "제목 없는 프로젝트", "未命名项目") });
	await shell?.runStudioAction?.("view.setMode", { mode: "scene" });
	shell?.frameAll?.();
	shell?.setAgentCollapsed?.(false);
}

export const TOUR_STEPS = [
	fromCamera("basics", "fly", (now) => now.nav.has("fly")),
	fromCamera("basics", "walk", (now) => WALK_KEYS.every((key) => now.walked.has(key))),
	// the camera tutorial's film words (dolly, orbit) mean nothing yet to a first-time visitor
	{ ...fromCamera("basics", "dolly", (now) => now.nav.has("dolly")), label: () => ko("Closer and farther", "가까이·멀리", "拉近推远") },
	{ ...fromCamera("basics", "orbit", (now) => now.nav.has("orbit")), label: () => ko("Circle around", "주위 돌기", "绕着转") },
	{ chapter: "basics", id: "pick", label: () => ko("Pick", "선택", "选择"), done: (now) => now.selected.startsWith("object:") },
	{ chapter: "basics", id: "move", label: () => ko("Move", "이동", "移动"), done: moved },
	{ chapter: "build", id: "photo", demo: true, label: () => ko("Photo to 3D", "사진으로 건물", "照片变建筑"), beacons: AGENT_BOX },
	{ chapter: "motion", id: "motion", demo: true, label: () => ko("Words to motion", "말로 모션", "用文字做动作"), beacons: AGENT_BOX },
	{
		chapter: "camera", id: "camera-mode", label: () => ko("Camera tab", "카메라 탭", "摄影机"),
		done: (now) => now.mode === "camera",
		beacons: modeBeacon("camera"),
	},
	fromCamera("camera", "shot", (now, base) => now.shots.length > base.shots.length || now.signals.has("shot")),
	{
		chapter: "camera", id: "look", label: () => ko("Look through", "샷 시점", "镜头视角"),
		done: (now) => now.looking,
		beacons: [{ role: "look-through", selector: ".dock-shot-look, .vp-look-through", side: "top" }],
	},
	{
		chapter: "camera", id: "lens", label: () => ko("Lens", "렌즈", "镜头焦距"),
		done: (now, base) => Math.abs(now.fov - base.fov) > 0.5,
		beacons: [{ role: "lens", selector: ".dock-lens-scrub", side: "left" }],
	},
	{
		chapter: "camera", id: "aspect", label: () => ko("Aspect", "화면 비율", "画幅"),
		done: (now, base) => now.aspect !== base.aspect,
		beacons: [{ role: "aspect", selector: ".dock-shot-ratios", side: "top" }],
	},
	// the new shot is a short cut at the playhead; stretched over the take, the rail and the play step see the whole ride
	// done when a shot that was there reaches the dashed line, the take's last frame (tour-step-help.jsx lengthSlack)
	fromCamera("rail", "length", (now, base) => now.frameCount > 0 && now.shots.some((shot) => base.shots.some((entry) => entry.id === shot.id) && shot.end >= now.frameCount - 1 - lengthSlack(now.frameCount))),
	fromCamera("rail", "rail", (now, base) => railed(now.shots) > railed(base.shots) || now.signals.has("rail")),
	{
		chapter: "rail", id: "refine", label: () => ko("Refine", "다듬기", "细调"),
		// the scene view comes round to look down on the rail (and out of the shot camera), so its dots are in sight
		enter: aimAtRail,
		done: refined,
	},
	// done once the ride has played to its end (playback loops) or was stopped: the next chapter clears the stage
	fromCamera("rail", "play", (now) => now.looking && now.playedThrough),
	{
		chapter: "model", id: "connect", label: () => ko("Connect a model", "모델 연결", "连接模型"),
		enter: clearStage,
		how: ({ role }) => CONNECT_HOW[role]?.() ?? null,
		done: (now) => now.connectOpen,
		beacons: CONNECT_TARGETS,
		// the hosted site has no agent server to connect to: its install card is where the tour ends
		final: ({ role }) => role === "install",
	},
	{
		chapter: "model", id: "providers", label: () => ko("Pick your model", "모델 고르기", "选择模型"),
		done: () => false,
		beacons: PROVIDER_TARGETS,
		final: () => true,
	},
];

/** The Studio state the steps read, from the shell and the tour's own event record. */
export function tourState(shell, record) {
	const objects = {};
	for (const object of shell?.sceneObjects ?? []) if (object?.id) objects[object.id] = { x: Number(object.x) || 0, z: Number(object.z) || 0 };
	return {
		mode: shell?.workflowMode ?? "",
		selected: String(shell?.selectedHierarchyId ?? ""),
		objects,
		frame: Number(shell?.tlFrame) || 0,
		frameCount: Number(shell?.tlFrameCount) || 0,
		fps: Number(shell?.tlFps) || 24,
		playing: Boolean(shell?.tlPlaying),
		looking: Boolean(shell?.lookThroughShot),
		fov: Number(shell?.fovDeg) || 0,
		aspect: String(shell?.shotAspectKey ?? ""),
		shots: (shell?.shots ?? []).map((shot) => ({
			id: shot.id,
			frames: shot.endFrame - shot.startFrame + 1,
			end: shot.endFrame,
			rail: Array.isArray(shot.camera?.cameraRail) && shot.camera.cameraRail.length >= 2,
			railShape: JSON.stringify([shot.camera?.cameraRail ?? null, shot.camera?.craneHeight ?? null]),
		})),
		nav: record.nav,
		walked: record.walked,
		signals: record.signals,
		connectOpen: Boolean(record.connectOpen),
		playedThrough: Boolean(record.playedThrough),
	};
}
