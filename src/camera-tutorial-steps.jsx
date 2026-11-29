// The camera steps of the first-open tour (studio-tour-steps.jsx): the eight steps, and where the last four point.
import { ko } from "./locale.js";

/** Right-button + these six keys is one gesture, so the walk step only counts
 * once every key has actually been pressed (the landing page's rule). */
export const WALK_KEYS = ["w", "a", "s", "d", "q", "e"];

// the orbit modifier and the undo shortcut as this computer's keyboard labels them
const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform ?? "");
export const ORBIT_KEY = MAC ? "⌥ Option" : "Alt";
export const UNDO_KEYS = MAC ? "⌘Z" : "Ctrl+Z";

export const CAMERA_TUTORIAL_STEPS = [
	{
		kind: "fly",
		label: ko("Look", "보기", "环顾"), // the dictionary's "Look" is an appearance
		how: () => ko("First, moving the view. In the big 3D area (the viewport), hold the right mouse button and drag: the view turns like your head.",
			"먼저 화면 움직이는 법입니다. 가운데 큰 3D 화면(뷰포트)에서 마우스 오른쪽 버튼을 누른 채 끌어 보세요. 고개를 돌리듯 시점이 돌아갑니다.",
			"先学移动视角。在中间的大 3D 画面（视口）里按住鼠标右键拖动：视角会像转头一样转动。",
		),
	},
	{
		kind: "walk",
		label: ko("Walk", "걷기"),
		how: ({ walked }) => {
			const keys = (
				<span className="camera-tutorial-keys">
					{WALK_KEYS.map((key) => (
						<kbd key={key} data-key={key} data-done={walked.has(key) ? 1 : 0}>{key.toUpperCase()}</kbd>
					))}
				</span>
			);
			return ko(<>Keep the right button held and press each key once: {keys} W A S D walk forward, left, back and right; Q E go down and up. Each key lights up when done.</>,
				<>오른쪽 버튼을 계속 누른 채로 각 키를 한 번씩 눌러 보세요: {keys} W A S D는 앞·왼쪽·뒤·오른쪽으로, Q E는 아래·위로 움직입니다. 누른 키는 표시가 바뀝니다.</>,
				<>保持按住右键，把每个键各按一次：{keys} W A S D 向前、左、后、右走，Q E 向下、向上。按过的键会亮起。</>,
			);
		},
	},
	{
		kind: "dolly",
		label: ko("Dolly", "돌리"),
		how: () => ko("Scroll the mouse wheel (or two fingers on a trackpad) in the viewport: the view moves closer and farther.",
			"뷰포트 위에서 마우스 휠을 굴려 보세요(트랙패드는 두 손가락으로 위아래). 화면이 가까워지고 멀어집니다.",
			"在视口上滚动鼠标滚轮（触控板用两指上下滑）：画面会拉近、推远。",
		),
	},
	{
		kind: "orbit",
		label: ko("Orbit", "궤도"),
		how: () => ko(<>Hold <kbd>Alt</kbd> (<kbd>⌥ Option</kbd> on Mac) and left-drag to circle the character.</>,
			<><kbd>Alt</kbd>(맥은 <kbd>⌥ Option</kbd>)을 누른 채 왼쪽 버튼을 끌어 인물 주위를 도세요.</>,
			<>按住 <kbd>Alt</kbd>（Mac 上是 <kbd>⌥ Option</kbd>），用左键拖动，绕着角色转。</>,
		),
	},
	{
		kind: "shot",
		label: ko("Shot", "샷"),
		// The control lives in another region than the card, so the card says
		// which way to look before it says what to do.
		where: ko("↓ Timeline, Camera Cuts", "↓ 타임라인 Camera Cuts"),
		how: () => ko(<>In the timeline's Camera Cuts lane click <b>+ Add shot</b>. That is your cut.</>,
			<>타임라인의 Camera Cuts 레인에서 <b>+ 샷 추가</b>를 누르세요. 그게 컷입니다.</>,
			<>在时间线的“摄影机剪辑”轨道上点击 <b>+ 添加镜头</b>。这就是一个镜头。</>,
		),
	},
	{
		kind: "length",
		label: ko("Length", "길이"),
		where: ko("↓ Timeline, Camera Cuts", "↓ 타임라인 Camera Cuts"),
		how: () => ko(<>Drag the right edge of the shot block to the right, up to the dashed line at the end of the timeline. The shot then lasts as long as the motion.</>,
			<>샷 블록의 오른쪽 끝(⋮)을 잡고 타임라인 끝의 점선까지 오른쪽으로 끌어 늘리세요. 그러면 샷이 모션 전체 길이만큼 됩니다.</>,
			<>抓住镜头块的右端（⋮），向右拖到时间线末尾的虚线处。镜头就和整段动作一样长了。</>,
		),
	},
	{
		kind: "rail",
		label: ko("Rail", "레일"),
		where: ko("↓ Timeline, Camera Cuts", "↓ 타임라인 Camera Cuts"),
		how: () => ko(<>Select the shot, click <b>Draw rail</b> in the camera bar, and drag a line across the top view. That line is the dolly move.</>,
			<>샷을 선택하고 카메라 바의 <b>레일 그리기</b>를 누른 뒤, 탑뷰에 선을 그으세요. 그 선이 돌리 이동입니다.</>,
			<>选中镜头，点击摄影机栏里的 <b>绘制轨道</b>，然后在顶视图中拖出一条线。这条线就是推轨移动。</>,
		),
	},
	{
		kind: "play",
		label: ko("Play", "재생"),
		where: ko("↘ Shot Camera monitor", "↘ Shot Camera 모니터"),
		how: () => ko(<>Click <b>Look through</b> in the Shot monitor, then press <b>▶</b>. The camera rides the rail while the character walks. <kbd>Esc</kbd> returns to the free camera.</>,
			<>Shot Camera 모니터의 <b>샷 시점</b>을 누른 다음 <b>▶</b>를 누르세요. 인물이 걷는 동안 카메라가 레일을 탑니다. <kbd>Esc</kbd>로 자유 카메라로 돌아옵니다.</>,
			<>在镜头监视器里点击 <b>镜头视角</b>，再按 <b>▶</b>。角色行走时，摄影机沿轨道移动。按 <kbd>Esc</kbd> 回到自由摄影机。</>,
		),
	},
];

export const NAV_KINDS = new Set(["fly", "walk", "dolly", "orbit"]);
export const SIGNAL_KINDS = new Set(["shot", "rail"]);

// Where each of the last four steps actually happens (#211). The card names
// the gesture; these pin a numbered circle and a caption onto the control
// itself, so "click + Add shot" stops being a treasure hunt across two panes.
//
// `absent`/`requires` gate a beacon on the studio's own state instead of on
// tutorial bookkeeping: the camera bar (.tl-rail-draw) only exists once a shot
// is selected, which is exactly the moment the rail step's advice changes.
export const TUTORIAL_BEACONS = {
	shot: [
		{ role: "add-shot", selector: ".tl-track.shots .tl-track-add", label: () => ko("Click here", "여기를 클릭") },
	],
	length: [
		// the edge handle only shows on hover, so the beacon stands on the block's right end; the card goes above, off
		// the lane the edge is dragged along
		{ role: "shot-edge", selector: ".tl-track.shots .tl-shot-block .tl-shot-edge.end", side: "top", label: () => ko("Drag this edge to the right", "이 끝을 오른쪽으로 끌기") },
	],
	rail: [
		{
			role: "select-shot",
			selector: ".tl-track.shots .tl-shot-block:not(.selected)",
			absent: ".tl-rail-draw",
			side: "top",
			label: () => ko("1. Select the shot", "1. 샷을 선택"),
		},
		{ role: "draw-rail", selector: ".tl-rail-draw", absent: '.app[data-rail-draw="1"]', label: () => ko("2. Click Draw rail", "2. 레일 그리기 누르기") },
		// The Top-View becomes an active drawing surface after the tool is armed.
		{ role: "top-view", selector: ".vp-inset", requires: '[data-rail-draw="1"]', label: () => ko("3. Draw the line in the top view", "3. 탑뷰에 선 긋기") },
	],
	play: [
		// Look through sits in the bottom dock; an embedded view keeps it on the viewport card.
		// data-tutorial-looking is on the .app root while the shot camera is the view (studio-tour.jsx).
		{ role: "look-through", selector: ".dock-shot-look, .vp-look-through", absent: ".app[data-tutorial-looking]", label: () => ko("1. Look through the shot camera", "1. 샷 카메라로 보기") },
		{ role: "press-play", selector: ".tl-transport .tl-btn.play", requires: ".app[data-tutorial-looking]", label: () => ko("2. Press play", "2. 재생 누르기") },
	],
};
