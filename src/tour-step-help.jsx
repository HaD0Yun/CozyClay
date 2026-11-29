// What the tour's card says besides a step's instruction (studio-tour.jsx): a live line on how far the visitor has
// got (`progress`, read from the same state the step is judged by, so it never says done before the step is), and
// more help once the visitor has been on a step for a while without finishing it (`stuck`): the usual reasons the
// gesture does not take.
import { ko } from "./locale.js";
import { WALK_KEYS } from "./camera-tutorial-steps.jsx";

/** How close the shot's end may stay to the take's last frame and count as there (the drag snaps to frames). */
export const lengthSlack = (frameCount) => Math.max(6, Math.round(frameCount * 0.03));
const seconds = (frames, fps) => (frames / (fps || 24)).toFixed(1);

/** The shot the length step watches: the first one that was there when the step began. */
function lengthShot(now, base) {
	return now.shots.find((shot) => base.shots.some((entry) => entry.id === shot.id)) ?? null;
}

export const STEP_HELP = {
	fly: {
		stuck: () => ko("The pointer has to be over the 3D view. On a trackpad, click with two fingers and keep them down while you move.",
			"마우스 커서가 가운데 3D 화면 위에 있어야 합니다. 트랙패드라면 두 손가락으로 누른 채(오른쪽 클릭) 움직여 보세요.",
			"鼠标指针要在中间的 3D 画面上。用触控板的话，两指按下（右键）不松开再移动。"),
	},
	walk: {
		progress: (now) => {
			const left = WALK_KEYS.filter((key) => !now.walked.has(key)).map((key) => key.toUpperCase());
			return left.length === WALK_KEYS.length ? null : ko(`Left to press: ${left.join(" ")}`, `남은 키: ${left.join(" ")}`, `还剩：${left.join(" ")}`);
		},
		stuck: () => ko("The keys only work while the right button is held down: press it first, keep it down, then tap the key. If a text box has the cursor, click the 3D view once first.",
			"키는 오른쪽 버튼을 누르고 있는 동안에만 먹습니다. 오른쪽 버튼을 먼저 누르고, 떼지 않은 채 키를 눌러 보세요. 글 입력칸에 커서가 있으면 3D 화면을 한 번 클릭한 뒤 하세요.",
			"只有按住右键时按键才有效：先按住右键不松开，再按键。如果光标在输入框里，先点一下 3D 画面。"),
	},
	dolly: {
		stuck: () => ko("Put the pointer over the 3D view and roll the wheel. On a trackpad, slide two fingers up and down.",
			"커서를 3D 화면 위에 두고 휠을 굴려 보세요. 트랙패드라면 두 손가락으로 위아래로 쓸어 보세요.",
			"把指针放在 3D 画面上滚动滚轮。触控板用两指上下滑。"),
	},
	orbit: {
		stuck: () => ko("Press the key first and keep it down, then drag with the left button. Dragging without the key moves or selects things instead.",
			"키를 먼저 누르고 떼지 않은 채 왼쪽 버튼으로 끌어야 합니다. 키 없이 끌면 회전이 아니라 선택이나 이동이 됩니다.",
			"先按住这个键不松开，再用左键拖动。不按键拖动会变成选择或移动。"),
	},
	pick: {
		stuck: () => ko("Click right on a face of the cube, inside the outline. You can also click Cube under Props in the Outliner on the left.",
			"테두리 안, 큐브의 면 위를 정확히 클릭하세요. 왼쪽 아웃라이너의 소품 아래 '큐브'를 눌러도 됩니다.",
			"在框内准确点击立方体的一个面。也可以点击左侧大纲里“道具”下的“立方体”。"),
	},
	move: {
		progress: (now) => (now.selected.startsWith("object:") ? null
			: ko("The cube is no longer selected, so its arrows are gone. Click the cube again.", "큐브 선택이 풀려 화살표가 사라졌습니다. 큐브를 다시 클릭하세요.", "立方体没有选中，箭头消失了。再点击一下立方体。")),
		stuck: () => ko("Press on the arrow itself (its shaft or tip) and drag along it. Clicking the empty floor drops the selection.",
			"화살표 자체(막대나 뾰족한 끝)를 누른 채 그 방향으로 끌어야 합니다. 빈 바닥을 누르면 선택이 풀립니다.",
			"按住箭头本身（杆或尖端）沿它拖动。点击空地面会取消选择。"),
	},
	"camera-mode": {
		stuck: () => ko("It is in the row of icons at the top middle of the 3D view, the one shaped like a film camera.",
			"3D 화면 위쪽 가운데 아이콘 줄에서 영상 카메라 모양 아이콘입니다.",
			"在 3D 画面上方中间那一排图标里，摄像机形状的那个。"),
	},
	shot: {
		stuck: () => ko("In the timeline at the bottom, the Camera Cuts row has a + button at its left. Click it once.",
			"아래 타임라인에서 카메라 컷 줄 왼쪽에 있는 + 버튼입니다. 한 번만 누르세요.",
			"在下方时间线里，“摄影机剪辑”这一行左边的 + 按钮。点一次。"),
	},
	look: {
		stuck: () => ko("Bottom right, under the small shot picture: the button with an eye.", "오른쪽 아래, 작은 샷 화면 아래의 눈 모양 버튼입니다.", "右下角，小镜头画面下方带眼睛的按钮。"),
	},
	lens: {
		stuck: () => ko("Press on the number and keep the button down while you move left or right. Or click the small < > arrows beside it: each click is the next lens.",
			"숫자 위에서 누른 채 손을 떼지 말고 좌우로 움직이세요. 또는 양옆의 작은 < > 화살표를 누르면 한 단계씩 바뀝니다.",
			"在数字上按住不松开，左右移动。或者点它两边的小 < > 箭头，每点一次换一档。"),
	},
	length: {
		progress: (now, base) => {
			const shot = lengthShot(now, base);
			if (!shot || !now.frameCount) return null;
			const left = now.frameCount - 1 - shot.end;
			return left <= lengthSlack(now.frameCount) ? null
				: ko(`Now ${seconds(shot.frames, now.fps)} s of ${seconds(now.frameCount, now.fps)} s: ${seconds(left, now.fps)} s more to the dashed line.`,
					`지금 ${seconds(shot.frames, now.fps)}초 / 목표 ${seconds(now.frameCount, now.fps)}초. 점선까지 ${seconds(left, now.fps)}초 더 끌어 주세요.`,
					`现在 ${seconds(shot.frames, now.fps)} 秒 / 目标 ${seconds(now.frameCount, now.fps)} 秒。离虚线还差 ${seconds(left, now.fps)} 秒。`);
		},
		stuck: () => ko("Grab the thin ⋮ handle on the shot's right edge (the ring marks it), not the middle of the block: the middle moves the whole shot.",
			"블록 가운데가 아니라 오른쪽 끝의 얇은 ⋮ 손잡이(링으로 표시된 곳)를 잡아야 합니다. 가운데를 잡으면 샷 전체가 옮겨집니다.",
			"要抓镜头右端细细的 ⋮ 把手（圆圈标出的地方），不是中间：抓中间会移动整个镜头。"),
	},
	// the rail step's help follows the target its card is on (studio-tour-steps.jsx RAIL_HOW)
	rail: {
		stuck: ({ role }) => (role === "top-view"
			? ko("In the top view, press and draw the whole line in one go, then let go: the rail is made when you release.",
				"탑뷰에서 누른 채로 선을 한 번에 쭉 그은 뒤 손을 떼세요. 손을 떼는 순간 레일이 생깁니다.",
				"在俯视图里按住，一笔画完整条线再松开：松开时轨道才生成。")
			: role === "draw-rail"
				? ko("Once the shot is selected, Draw rail appears at the top left of the timeline, next to Follow (the ring marks it).",
					"레일 그리기 버튼은 샷을 선택하면 타임라인 왼쪽 위, 따라보기 옆에 생깁니다(링으로 표시된 곳).",
					"选中镜头后，时间线上方会出现一条栏，绘制轨道就在那里（圆圈标出的地方）。")
				: ko("Click the middle of the Shot 1 block in the Camera Cuts row (not its edges, which change its length).",
					"카메라 컷 줄의 'Shot 1' 블록 가운데를 클릭하세요. 양쪽 끝을 누르면 길이 조절이 됩니다.",
					"点击“摄影机剪辑”行里 Shot 1 块的中间（两端是调长度的）。")),
	},
	refine: {
		stuck: () => ko("Clicking a dot only selects it: press on the dot and drag before you let go.",
			"점을 클릭만 하면 선택만 됩니다. 점을 누른 채 끌고 나서 손을 떼세요.",
			"只点一下只是选中：按住点拖动后再松开。"),
	},
	play: {
		progress: (now) => (now.playing && !now.looking
			? ko("It is playing, but not through the shot camera: click Look through as well.", "재생 중이지만 샷 시점이 꺼져 있습니다. 샷 시점도 눌러 주세요.", "正在播放，但没有用镜头视角：也点一下镜头视角。")
			: now.playing ? ko("Playing… the guide goes on by itself at the end.", "재생 중… 끝나면 저절로 다음 안내로 넘어갑니다.", "正在播放…播完后向导会自己继续。")
				: null),
	},
};
